//! `feature-map audit`: check feature records against the codebase and PRs.
//!
//! - `--paths`: verify every claimed path of every active record exists on the
//!   repo's default branch (local checkout first, GitHub API fallback).
//! - `--pr owner/repo#N`: detect deleted/renamed/emptied claimed paths, touched
//!   features, and unclaimed new source files in a PR.
//! - `--since YYYY-MM-DD`: audit merged PRs across mapped repos since a date.

use crate::commands::which::{lookup, matches_prefix, repo_prefixes, strip_leading_dot_slash};
use crate::ignore::{ignored, load_ignore_entries};
use crate::index::load_or_build_index;
use crate::records::{
    extract_path_entries, get_str, get_val, has_secret_shape, load_record, record_paths,
};
use crate::workspace::{rel_slash, Workspace, WorkspaceArgs};
use anyhow::{bail, Result};
use chrono::{DateTime, NaiveDate, Utc};
use clap::Args;
use serde_json::{json, Value as JsonValue};
use serde_yaml::Value as YamlValue;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

const DEFAULT_GH_TIMEOUT_SECS: u64 = 15;
static GH_TIMEOUT_SECS: AtomicU64 = AtomicU64::new(DEFAULT_GH_TIMEOUT_SECS);
pub const MAX_CONTENTS_CALLS: usize = 300;
pub const SINCE_LIST_LIMIT: usize = 500;

const MTIME_NOTE: &str = "records_not_touched compares each record file's mtime on disk with the PR's mergedAt; it is a heuristic (a checkout can reset mtimes)";

#[derive(Debug, Args)]
pub struct AuditArgs {
    #[command(flatten)]
    pub workspace: WorkspaceArgs,

    /// Check that every claimed path exists on the default branch (default mode)
    #[arg(long)]
    pub paths: bool,

    /// Report one PR (repeatable), as owner/repo#N
    #[arg(long = "pr", value_name = "OWNER/REPO#N")]
    pub prs: Vec<String>,

    /// Report every PR merged on or after this date in mapped repos
    #[arg(long, value_name = "YYYY-MM-DD")]
    pub since: Option<String>,

    /// With --since, report at most this many PRs, newest first
    #[arg(long, default_value_t = 200)]
    pub max_prs: usize,

    /// Check paths against GitHub even when a local checkout exists
    #[arg(long)]
    pub remote: bool,

    /// Fetch origin once per local checkout before checking paths (fail-open)
    #[arg(long)]
    pub fetch: bool,

    /// Default GitHub org/owner when a repo has no configured GitHub slug
    #[arg(long, env = "FEATURE_MAP_GITHUB_ORG")]
    pub org: Option<String>,

    /// Print one stable JSON object
    #[arg(long)]
    pub json: bool,

    /// Exit 2 when any path is missing or any PR deletes a claimed path
    #[arg(long)]
    pub strict: bool,

    /// Per-call timeout in seconds for `gh` subprocesses (0 disables)
    #[arg(long, env = "FEATURE_MAP_GH_TIMEOUT_SECS", default_value_t = DEFAULT_GH_TIMEOUT_SECS)]
    pub gh_timeout: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    pub kind: &'static str,
    pub repo: String,
    pub path: String,
}

#[derive(Debug, Clone)]
pub struct AuditRecord {
    pub id: String,
    pub record: String,
    pub record_abs: PathBuf,
    pub status: String,
    pub claims: Vec<Claim>,
}

impl AuditRecord {
    pub fn active(&self) -> bool {
        self.status != "retired"
    }
}

fn as_written(path: &str) -> &str {
    strip_leading_dot_slash(path)
}

fn usable_path(p: &str) -> bool {
    !p.is_empty() && !p.contains('*') && !p.contains('\n') && !p.contains('\r')
}

pub fn claims_of(fm: &serde_yaml::Mapping, default_repo: Option<&str>) -> Vec<Claim> {
    let mut out: Vec<Claim> = Vec::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut push = |kind: &'static str, repo: &str, path: &str, out: &mut Vec<Claim>| {
        let repo = repo.trim().to_ascii_lowercase();
        let path = as_written(path.trim());
        if repo.is_empty() || !usable_path(path) || path.trim_end_matches('/').is_empty() {
            return;
        }
        let key = (repo.clone(), path.trim_end_matches('/').to_string());
        if seen.insert(key) {
            out.push(Claim {
                kind,
                repo,
                path: path.to_string(),
            });
        }
    };
    for kind in ["paths", "shared_paths"] {
        for (r, p) in extract_path_entries(fm, kind, default_repo) {
            push(kind, &r, &p, &mut out);
        }
    }
    if let Some(YamlValue::Sequence(seq)) = get_val(fm, "files") {
        for item in seq {
            let Some(s) = item.as_str() else { continue };
            let cleaned = s.trim().trim_matches('`');
            let cleaned = cleaned.split('#').next().unwrap_or("").trim();
            if let Some((repo, path)) = cleaned.split_once(':') {
                if !path.chars().any(char::is_whitespace) {
                    push("files", repo, path, &mut out);
                }
            } else if let Some(def) = default_repo {
                if !cleaned.chars().any(char::is_whitespace) {
                    push("files", def, cleaned, &mut out);
                }
            }
        }
    }
    out
}

pub fn load_records(ws: &Workspace) -> Vec<AuditRecord> {
    let mut out = Vec::new();
    for path in record_paths(&ws.features_dir) {
        let Ok((fm, _)) = load_record(&path) else {
            continue;
        };
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let id = get_str(&fm, "id").unwrap_or(&stem).trim().to_string();
        out.push(AuditRecord {
            id,
            record: rel_slash(&path, &ws.root),
            record_abs: path.clone(),
            status: get_str(&fm, "status").unwrap_or("").trim().to_string(),
            claims: claims_of(&fm, ws.default_repo.as_deref()),
        });
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

pub fn error_class(stderr: &str) -> &'static str {
    let s = stderr.to_ascii_lowercase();
    if s.contains("http 404") || s.contains("not found") || s.contains("could not resolve to") {
        "not_found"
    } else if s.contains("http 401") || s.contains("gh auth login") || s.contains("authentication")
    {
        "auth"
    } else if s.contains("rate limit") {
        "rate_limited"
    } else if s.contains("http 403") {
        "forbidden"
    } else if s.contains("http 5") {
        "server_error"
    } else if s.contains("timeout")
        || s.contains("timed out")
        || s.contains("connection")
        || s.contains("could not resolve host")
        || s.contains("network")
    {
        "network"
    } else {
        "gh_error"
    }
}

fn run_gh_bytes(args: &[&str]) -> std::result::Result<Vec<u8>, &'static str> {
    let mut child = Command::new("gh")
        .args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "gh_unavailable")?;
    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let out_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(ref mut r) = stdout_pipe {
            let _ = r.read_to_end(&mut buf);
        }
        buf
    });
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(ref mut r) = stderr_pipe {
            let _ = r.read_to_end(&mut buf);
        }
        buf
    });
    let timeout_secs = GH_TIMEOUT_SECS.load(Ordering::Relaxed);
    let status = if timeout_secs == 0 {
        child.wait().map_err(|_| "gh_unavailable")?
    } else {
        let deadline = Instant::now() + Duration::from_secs(timeout_secs);
        loop {
            match child.try_wait().map_err(|_| "gh_unavailable")? {
                Some(s) => break s,
                None if Instant::now() >= deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_handle.join();
                    let _ = err_handle.join();
                    return Err("timeout");
                }
                None => std::thread::sleep(Duration::from_millis(25)),
            }
        }
    };
    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();
    if !status.success() {
        return Err(error_class(&String::from_utf8_lossy(&stderr)));
    }
    Ok(stdout)
}

fn run_gh_json(args: &[&str]) -> std::result::Result<JsonValue, &'static str> {
    let bytes = run_gh_bytes(args)?;
    serde_json::from_slice(&bytes).map_err(|_| "bad_json")
}

fn url_path(p: &str) -> String {
    let mut out = String::new();
    for b in p.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub fn default_git_ref(dir: &Path) -> Option<String> {
    for r in ["origin/HEAD", "origin/main", "origin/master", "HEAD"] {
        let ok = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["rev-parse", "--verify", "--quiet"])
            .arg(format!("{}^{{commit}}", r))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            return Some(r.to_string());
        }
    }
    None
}

fn git_fetch(dir: &Path) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["fetch", "--quiet", "origin"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn local_exists(
    dir: &Path,
    git_ref: &str,
    paths: &[String],
) -> std::result::Result<Vec<bool>, &'static str> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let mut input = String::new();
    for p in paths {
        input.push_str(git_ref);
        input.push(':');
        input.push_str(p.trim_end_matches('/'));
        input.push('\n');
    }
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["cat-file", "--batch-check"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "git_unavailable")?;
    let mut stdin = child.stdin.take().ok_or("git_error")?;
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(input.as_bytes());
    });
    let output = child.wait_with_output().map_err(|_| "git_error")?;
    let _ = writer.join();
    if !output.status.success() {
        return Err("git_error");
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() != paths.len() {
        return Err("git_error");
    }
    Ok(lines
        .iter()
        .map(|l| !(l.ends_with(" missing") || l.ends_with(" ambiguous")))
        .collect())
}

pub fn tree_set_from_json(v: &JsonValue) -> Option<(HashSet<String>, bool)> {
    let tree = v.get("tree")?.as_array()?;
    let mut set = HashSet::new();
    for item in tree {
        let kind = item.get("type").and_then(|t| t.as_str()).unwrap_or("");
        if kind != "blob" && kind != "tree" {
            continue;
        }
        if let Some(p) = item.get("path").and_then(|p| p.as_str()) {
            set.insert(p.to_string());
        }
    }
    let truncated = v
        .get("truncated")
        .and_then(|t| t.as_bool())
        .unwrap_or(false);
    Some((set, truncated))
}

pub fn tree_has(set: &HashSet<String>, path: &str) -> bool {
    set.contains(path.trim_end_matches('/'))
}

fn remote_exists(
    slug: &str,
    paths: &[String],
) -> std::result::Result<(Vec<Option<bool>>, &'static str), &'static str> {
    let repo_url = format!("repos/{}", slug);
    let branch_raw = run_gh_bytes(&["api", &repo_url, "--jq", ".default_branch"])?;
    let branch = String::from_utf8_lossy(&branch_raw).trim().to_string();
    if branch.is_empty() || branch.contains(char::is_whitespace) {
        return Err("no_default_branch");
    }
    let tree_url = format!("repos/{}/git/trees/{}?recursive=1", slug, url_path(&branch));
    let tree = run_gh_json(&["api", &tree_url])?;
    let (set, truncated) = tree_set_from_json(&tree).ok_or("bad_json")?;
    if !truncated {
        return Ok((
            paths.iter().map(|p| Some(tree_has(&set, p))).collect(),
            "remote",
        ));
    }
    let mut out = Vec::with_capacity(paths.len());
    for (i, p) in paths.iter().enumerate() {
        if i >= MAX_CONTENTS_CALLS {
            out.push(None);
            continue;
        }
        let url = format!(
            "repos/{}/contents/{}?ref={}",
            slug,
            url_path(p.trim_end_matches('/')),
            url_path(&branch)
        );
        match run_gh_bytes(&["api", &url, "--silent"]) {
            Ok(_) => out.push(Some(true)),
            Err("not_found") => out.push(Some(false)),
            Err(class) => return Err(class),
        }
    }
    Ok((out, "remote-contents"))
}

#[derive(Debug, Default)]
struct PathsReport {
    checked: Vec<JsonValue>,
    missing: Vec<JsonValue>,
    off_default: Vec<JsonValue>,
    unchecked: Vec<JsonValue>,
    checked_paths: usize,
    records: usize,
}

struct GhCtx {
    slugs: BTreeMap<String, String>,
    org: Option<String>,
}

pub fn is_off_default_allowed(kind: &str) -> bool {
    kind == "files"
}

fn audit_paths(
    ws: &Workspace,
    records: &[AuditRecord],
    gh: &GhCtx,
    remote_only: bool,
    fetch: bool,
    errors: &mut Vec<JsonValue>,
) -> PathsReport {
    let mut report = PathsReport::default();
    let mut by_repo: BTreeMap<String, Vec<(&AuditRecord, &Claim)>> = BTreeMap::new();
    for r in records.iter().filter(|r| r.active()) {
        report.records += 1;
        for c in &r.claims {
            by_repo.entry(c.repo.clone()).or_default().push((r, c));
        }
    }

    for (repo, items) in &by_repo {
        let plist: Vec<String> = items.iter().map(|(_, c)| c.path.clone()).collect();
        let mut result: Option<(Vec<Option<bool>>, &'static str)> = None;
        let mut reason = String::new();

        if !remote_only {
            match ws.repo_checkout(repo) {
                Some(dir) => {
                    if fetch && !git_fetch(&dir) {
                        errors.push(json!({"repo": repo, "error": "fetch_failed"}));
                    }
                    match default_git_ref(&dir) {
                        Some(r) => match local_exists(&dir, &r, &plist) {
                            Ok(v) => result = Some((v.into_iter().map(Some).collect(), "local")),
                            Err(class) => reason = format!("local check failed: {}", class),
                        },
                        None => reason = "local checkout has no git commits".to_string(),
                    }
                }
                None => reason = "no local checkout".to_string(),
            }
        }

        if result.is_none() {
            match ws.slug_for(repo, &gh.slugs, gh.org.as_deref()) {
                Some(slug) => match remote_exists(&slug, &plist) {
                    Ok(v) => result = Some(v),
                    Err(class) => {
                        let prefix = if reason.is_empty() {
                            String::new()
                        } else {
                            format!("{}; ", reason)
                        };
                        reason = format!("{}github check failed: {}", prefix, class);
                        errors.push(json!({"repo": repo, "error": class}));
                    }
                },
                None => {
                    let prefix = if reason.is_empty() {
                        String::new()
                    } else {
                        format!("{}; ", reason)
                    };
                    reason = format!("{}no GitHub owner known (pass --org)", prefix);
                }
            }
        }

        match result {
            Some((exists, method)) => {
                let mut missing_here = 0usize;
                let mut off_here = 0usize;
                let mut unchecked_here = 0usize;
                for ((rec, claim), state) in items.iter().zip(exists) {
                    let ok = match state {
                        Some(ok) => ok,
                        None => {
                            unchecked_here += 1;
                            continue;
                        }
                    };
                    report.checked_paths += 1;
                    if !ok {
                        let row = json!({
                            "feature": rec.id,
                            "kind": claim.kind,
                            "path": claim.path,
                            "record": rec.record,
                            "repo": repo,
                            "status": rec.status,
                        });
                        if is_off_default_allowed(claim.kind) {
                            off_here += 1;
                            report.off_default.push(row);
                        } else {
                            missing_here += 1;
                            report.missing.push(row);
                        }
                    }
                }
                report.checked.push(json!({
                    "files_off_default": off_here,
                    "method": method,
                    "missing": missing_here,
                    "partial": unchecked_here > 0,
                    "paths": plist.len(),
                    "repo": repo,
                    "unchecked_paths": unchecked_here,
                }));
            }
            None => report.unchecked.push(json!({
                "paths": plist.len(),
                "reason": reason,
                "repo": repo,
            })),
        }
    }

    let key = |m: &JsonValue| {
        (
            m["feature"].as_str().unwrap_or("").to_string(),
            m["repo"].as_str().unwrap_or("").to_string(),
            m["path"].as_str().unwrap_or("").to_string(),
        )
    };
    report.missing.sort_by_key(key);
    report.off_default.sort_by_key(key);
    report
}

pub fn ensure_records(features_dir: &Path, records: &[AuditRecord]) -> Result<()> {
    if !features_dir.is_dir() {
        bail!(
            "features directory does not exist: {} (run `feature-map init` or pass --root)",
            features_dir.display()
        );
    }
    if records.is_empty() {
        bail!("no feature records found in {}", features_dir.display());
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrSpec {
    pub owner: String,
    pub repo: String,
    pub number: u64,
}

impl PrSpec {
    pub fn slug(&self) -> String {
        format!("{}/{}", self.owner, self.repo)
    }
    pub fn label(&self) -> String {
        format!("{}/{}#{}", self.owner, self.repo, self.number)
    }
}

pub fn parse_pr_spec(s: &str) -> Option<PrSpec> {
    let (slug, num) = s.trim().split_once('#')?;
    let (owner, repo) = slug.split_once('/')?;
    let ok = |t: &str| {
        !t.is_empty()
            && t.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    if !ok(owner) || !ok(repo) {
        return None;
    }
    let number: u64 = num.parse().ok()?;
    (number > 0).then(|| PrSpec {
        owner: owner.to_string(),
        repo: repo.to_string(),
        number,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrFile {
    pub path: String,
    pub status: String,
    pub previous: Option<String>,
}

pub fn parse_pr_files_api(bytes: &[u8]) -> Option<Vec<PrFile>> {
    let mut out = Vec::new();
    for page in serde_json::Deserializer::from_slice(bytes).into_iter::<JsonValue>() {
        let page = page.ok()?;
        for f in page.as_array()? {
            let Some(path) = f.get("filename").and_then(|v| v.as_str()) else {
                continue;
            };
            out.push(PrFile {
                path: path.to_string(),
                status: f
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("modified")
                    .to_string(),
                previous: f
                    .get("previous_filename")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
            });
        }
    }
    Some(out)
}

pub fn parse_pr_view_files(v: &JsonValue) -> Vec<PrFile> {
    v.get("files")
        .and_then(|f| f.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|f| f.get("path").and_then(|p| p.as_str()))
                .map(|p| PrFile {
                    path: p.to_string(),
                    status: "modified".to_string(),
                    previous: None,
                })
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeletedClaim {
    pub path: String,
    pub how: String,
    pub feature: String,
    pub kind: String,
    pub record: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RenamedClaim {
    pub old_path: String,
    pub new_path: String,
    pub feature: String,
    pub old_path_named_by: Vec<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct PrFindings {
    pub deleted_but_claimed: Vec<DeletedClaim>,
    pub renamed_claimed: Vec<RenamedClaim>,
    pub touched: BTreeMap<String, (usize, String)>,
    pub unclaimed: Vec<String>,
    pub repo_mapped: bool,
    pub emptied_unchecked: bool,
}

pub fn deleted_paths(files: &[PrFile]) -> Vec<(String, &'static str)> {
    let mut out = BTreeSet::new();
    for f in files {
        match f.status.as_str() {
            "removed" => {
                out.insert((as_written(&f.path).to_string(), "removed"));
            }
            "renamed" => {
                if let Some(prev) = &f.previous {
                    if prev != &f.path {
                        out.insert((as_written(prev).to_string(), "renamed"));
                    }
                }
            }
            _ => {}
        }
    }
    out.into_iter().collect()
}

fn repo_claims<'a>(records: &'a [AuditRecord], repo: &str) -> Vec<(&'a AuditRecord, &'a Claim)> {
    records
        .iter()
        .filter(|r| r.active())
        .flat_map(|r| r.claims.iter().map(move |c| (r, c)))
        .filter(|(_, c)| c.repo.eq_ignore_ascii_case(repo))
        .collect()
}

pub fn folders_with_removals<'a>(
    records: &'a [AuditRecord],
    repo: &str,
    files: &[PrFile],
) -> Vec<(&'a AuditRecord, &'a Claim)> {
    let removed = deleted_paths(files);
    repo_claims(records, repo)
        .into_iter()
        .filter(|(_, c)| {
            let folder = c.path.trim_end_matches('/');
            removed
                .iter()
                .any(|(p, _)| p != folder && matches_prefix(&c.path, p))
        })
        .collect()
}

pub fn index_maps_repo(index: &JsonValue, repo: &str) -> bool {
    !repo_prefixes(index.get("features").and_then(|x| x.get("paths")), repo).is_empty()
}

pub fn map_repo_for(spec: &PrSpec, gh_slugs: &BTreeMap<String, String>) -> String {
    let slug = spec.slug();
    gh_slugs
        .iter()
        .find(|(_, s)| s.eq_ignore_ascii_case(&slug))
        .map(|(name, _)| name.clone())
        .unwrap_or_else(|| spec.repo.to_ascii_lowercase())
}

pub fn record_untouched(mtime: SystemTime, merged_at: &str) -> bool {
    let Ok(merged) = DateTime::parse_from_rfc3339(merged_at) else {
        return false;
    };
    let mtime: DateTime<Utc> = mtime.into();
    mtime < merged.with_timezone(&Utc)
}

pub fn pr_findings(
    index: &JsonValue,
    records: &[AuditRecord],
    repo: &str,
    files: &[PrFile],
    extra_ignore: &[String],
    head_tree: Option<&HashSet<String>>,
) -> PrFindings {
    let repo_l = repo.to_lowercase();
    let mut f = PrFindings {
        repo_mapped: index_maps_repo(index, &repo_l),
        ..Default::default()
    };
    let claims = repo_claims(records, repo);
    let new_name: BTreeMap<String, String> = files
        .iter()
        .filter(|x| x.status == "renamed")
        .filter_map(|x| {
            x.previous
                .as_ref()
                .map(|p| (as_written(p).to_string(), as_written(&x.path).to_string()))
        })
        .collect();

    let mut dbc = BTreeSet::new();
    let mut renamed = BTreeSet::new();
    for (path, how) in deleted_paths(files) {
        if how == "renamed" {
            if let Some(new) = new_name.get(&path) {
                let old_covered = claims.iter().any(|(_, c)| matches_prefix(&c.path, &path));
                let cover = claims
                    .iter()
                    .filter(|(_, c)| matches_prefix(&c.path, new))
                    .max_by_key(|(_, c)| (c.path.trim_end_matches('/').len(), c.path.clone()));
                if let Some((rec, _)) = cover {
                    if old_covered {
                        let mut named: Vec<String> = claims
                            .iter()
                            .filter(|(_, c)| c.path.trim_end_matches('/') == path)
                            .map(|(r, _)| r.id.clone())
                            .collect();
                        named.sort();
                        named.dedup();
                        renamed.insert(RenamedClaim {
                            old_path: path.clone(),
                            new_path: new.clone(),
                            feature: rec.id.clone(),
                            old_path_named_by: named,
                        });
                    }
                    continue;
                }
            }
        }
        for (r, c) in &claims {
            if c.path.trim_end_matches('/') == path {
                dbc.insert(DeletedClaim {
                    path: path.clone(),
                    how: how.to_string(),
                    feature: r.id.clone(),
                    kind: c.kind.to_string(),
                    record: r.record.clone(),
                });
            }
        }
    }

    let folders = folders_with_removals(records, repo, files);
    if !folders.is_empty() {
        match head_tree {
            Some(tree) => {
                for (r, c) in folders {
                    if !tree_has(tree, &c.path) {
                        dbc.insert(DeletedClaim {
                            path: c.path.clone(),
                            how: "emptied".to_string(),
                            feature: r.id.clone(),
                            kind: c.kind.to_string(),
                            record: r.record.clone(),
                        });
                    }
                }
            }
            None => f.emptied_unchecked = true,
        }
    }
    f.deleted_but_claimed = dbc.into_iter().collect();
    f.renamed_claimed = renamed.into_iter().collect();

    let by_id = index
        .get("features")
        .and_then(|x| x.get("by_id"))
        .and_then(|x| x.as_object());
    let record_of = |fid: &str| -> String {
        by_id
            .and_then(|b| b.get(fid))
            .and_then(|e| e.get("record"))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .or_else(|| {
                records
                    .iter()
                    .find(|r| r.id == fid)
                    .map(|r| r.record.clone())
            })
            .unwrap_or_default()
    };

    let mut unclaimed = BTreeSet::new();
    let mut seen = HashSet::new();
    for file in files {
        if !seen.insert(file.path.clone()) {
            continue;
        }
        let (_, ids) = lookup(index, &repo_l, &file.path);
        for fid in &ids {
            let rec = record_of(fid);
            let e = f.touched.entry(fid.clone()).or_insert((0, rec));
            e.0 += 1;
        }
        if ids.is_empty()
            && f.repo_mapped
            && file.status != "removed"
            && !ignored(&repo_l, as_written(&file.path), extra_ignore)
        {
            unclaimed.insert(file.path.clone());
        }
    }
    f.unclaimed = unclaimed.into_iter().collect();
    f
}

struct PrMeta {
    state: String,
    merged_at: Option<String>,
    head_sha: Option<String>,
    title: String,
    deletions_known: bool,
}

fn fetch_pr(spec: &PrSpec) -> std::result::Result<(PrMeta, Vec<PrFile>), &'static str> {
    let slug = spec.slug();
    let num = spec.number.to_string();
    let view = run_gh_json(&[
        "pr",
        "view",
        &num,
        "-R",
        &slug,
        "--json",
        "files,state,mergedAt,title,headRefOid",
    ])?;
    let api_url = format!("repos/{}/pulls/{}/files", slug, spec.number);
    let (files, deletions_known) = match run_gh_bytes(&["api", &api_url, "--paginate"])
        .ok()
        .and_then(|b| parse_pr_files_api(&b))
    {
        Some(files) => (files, true),
        None => (parse_pr_view_files(&view), false),
    };
    let raw_title = view
        .get("title")
        .and_then(|t| t.as_str())
        .unwrap_or("")
        .trim();
    let title = if has_secret_shape(raw_title) {
        "[title withheld]".to_string()
    } else {
        raw_title.chars().take(120).collect()
    };
    let meta = PrMeta {
        state: view
            .get("state")
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string(),
        merged_at: view
            .get("mergedAt")
            .and_then(|s| s.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        head_sha: view
            .get("headRefOid")
            .and_then(|s| s.as_str())
            .filter(|s| s.len() >= 7 && s.chars().all(|c| c.is_ascii_hexdigit()))
            .map(str::to_string),
        title,
        deletions_known,
    };
    Ok((meta, files))
}

fn head_tree(ws: &Workspace, repo: &str, slug: &str, sha: &str) -> Option<HashSet<String>> {
    if let Some(dir) = ws.repo_checkout(repo) {
        let out = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["ls-tree", "-r", "-t", "--name-only", "-z", sha])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        if let Ok(out) = out {
            if out.status.success() {
                return Some(
                    out.stdout
                        .split(|b| *b == 0)
                        .filter(|p| !p.is_empty())
                        .map(|p| String::from_utf8_lossy(p).to_string())
                        .collect(),
                );
            }
        }
    }
    let url = format!("repos/{}/git/trees/{}?recursive=1", slug, sha);
    let v = run_gh_json(&["api", &url]).ok()?;
    match tree_set_from_json(&v)? {
        (set, false) => Some(set),
        (_, true) => None,
    }
}

fn findings_json(
    spec: &PrSpec,
    map_repo: &str,
    meta: &PrMeta,
    files: usize,
    f: &PrFindings,
) -> JsonValue {
    json!({
        "deleted_but_claimed": f.deleted_but_claimed.iter().map(|d| json!({
            "feature": d.feature, "how": d.how, "kind": d.kind, "path": d.path, "record": d.record,
        })).collect::<Vec<_>>(),
        "deletions_known": meta.deletions_known,
        "emptied_folders_checked": !f.emptied_unchecked,
        "files_changed": files,
        "map_repo": map_repo,
        "merged_at": meta.merged_at,
        "pr": spec.label(),
        "renamed_claimed": f.renamed_claimed.iter().map(|r| json!({
            "feature": r.feature,
            "new_path": r.new_path,
            "old_path": r.old_path,
            "old_path_named_by": r.old_path_named_by,
        })).collect::<Vec<_>>(),
        "repo": spec.repo,
        "repo_mapped": f.repo_mapped,
        "state": meta.state,
        "title": meta.title,
        "touched_features": f.touched.iter().map(|(fid, (n, rec))| json!({
            "feature": fid, "files": n, "record": rec,
        })).collect::<Vec<_>>(),
        "unclaimed_source": f.unclaimed,
    })
}

#[derive(Debug, Default)]
struct SinceRun {
    specs: Vec<PrSpec>,
    found: usize,
    repos: usize,
    capped: bool,
    repos_at_list_limit: Vec<String>,
}

fn cap_newest_first(mut found: Vec<(String, PrSpec)>, max: usize) -> (Vec<PrSpec>, bool) {
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.label().cmp(&b.1.label())));
    let capped = found.len() > max;
    found.truncate(max);
    (found.into_iter().map(|(_, s)| s).collect(), capped)
}

fn since_prs(
    since: &str,
    max_prs: usize,
    index: &JsonValue,
    ws: &Workspace,
    gh: &GhCtx,
    errors: &mut Vec<JsonValue>,
) -> SinceRun {
    let mut repos: BTreeSet<String> = ws
        .repos
        .keys()
        .filter(|r| index_maps_repo(index, r))
        .cloned()
        .collect();
    if let Some(paths_obj) = index
        .get("features")
        .and_then(|f| f.get("paths"))
        .and_then(JsonValue::as_object)
    {
        for r in paths_obj.keys() {
            if index_maps_repo(index, r) {
                repos.insert(r.to_ascii_lowercase());
            }
        }
    }
    let search = format!("merged:>={}", since);
    let limit = SINCE_LIST_LIMIT.to_string();
    let mut found: Vec<(String, PrSpec)> = Vec::new();
    let mut run = SinceRun::default();
    let mut repos_with_prs = BTreeSet::new();
    for repo in repos {
        let Some(slug) = ws.slug_for(&repo, &gh.slugs, gh.org.as_deref()) else {
            errors.push(json!({"repo": repo, "error": "no_github_owner"}));
            continue;
        };
        match run_gh_json(&[
            "pr",
            "list",
            "-R",
            &slug,
            "--state",
            "merged",
            "--search",
            &search,
            "--json",
            "number,mergedAt",
            "--limit",
            &limit,
        ]) {
            Ok(v) => {
                let rows = v.as_array().cloned().unwrap_or_default();
                if rows.len() >= SINCE_LIST_LIMIT {
                    run.repos_at_list_limit.push(repo.clone());
                }
                let Some((owner, name)) = slug.split_once('/') else {
                    continue;
                };
                for p in rows {
                    let Some(number) = p.get("number").and_then(|n| n.as_u64()) else {
                        continue;
                    };
                    let merged = p
                        .get("mergedAt")
                        .and_then(|m| m.as_str())
                        .unwrap_or("")
                        .to_string();
                    repos_with_prs.insert(repo.clone());
                    found.push((
                        merged,
                        PrSpec {
                            owner: owner.to_string(),
                            repo: name.to_string(),
                            number,
                        },
                    ));
                }
            }
            Err(class) => errors.push(json!({"repo": repo, "error": class})),
        }
    }
    run.found = found.len();
    run.repos = repos_with_prs.len();
    let (specs, capped) = cap_newest_first(found, max_prs);
    run.specs = specs;
    run.capped = capped;
    run
}

#[derive(Debug, Default)]
pub struct AuditOpts {
    pub paths: bool,
    pub prs: Vec<String>,
    pub since: Option<String>,
    pub max_prs: usize,
    pub remote: bool,
    pub fetch: bool,
    pub org: Option<String>,
    pub gh_timeout: u64,
}

/// Run audit in-process and return `(json_report, strict_fail)`.
pub fn execute_audit(ws: &Workspace, opts: &AuditOpts) -> Result<(JsonValue, bool)> {
    GH_TIMEOUT_SECS.store(opts.gh_timeout, Ordering::Relaxed);
    let mut specs = Vec::new();
    for raw in &opts.prs {
        match parse_pr_spec(raw) {
            Some(s) => specs.push(s),
            None => bail!("--pr expects owner/repo#N"),
        }
    }
    if let Some(since) = &opts.since {
        if NaiveDate::parse_from_str(since, "%Y-%m-%d").is_err() || since.len() != 10 {
            bail!("--since expects a date like 2026-12-01");
        }
    }
    let do_paths = opts.paths || (specs.is_empty() && opts.since.is_none());

    let records = load_records(ws);
    ensure_records(&ws.features_dir, &records)?;
    let index = load_or_build_index(ws)?;
    let mut extra_ignore: BTreeSet<String> = index
        .get("features")
        .and_then(|f| f.get("ignore"))
        .and_then(|i| i.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    extra_ignore.extend(load_ignore_entries(ws));
    let extra_ignore: Vec<String> = extra_ignore.into_iter().collect();

    let (slugs, org) = ws.github_slugs(opts.org.as_deref());
    let gh = GhCtx { slugs, org };

    let mut errors: Vec<JsonValue> = Vec::new();
    let paths_report =
        do_paths.then(|| audit_paths(ws, &records, &gh, opts.remote, opts.fetch, &mut errors));

    let mut since_info: Option<JsonValue> = None;
    let max_prs = if opts.max_prs == 0 { 200 } else { opts.max_prs };
    if let Some(since) = &opts.since {
        let run = since_prs(since, max_prs, &index, ws, &gh, &mut errors);
        since_info = Some(json!({
            "capped_at_max_prs": run.capped,
            "max_prs": max_prs,
            "prs_found": run.found,
            "repos_at_list_limit": run.repos_at_list_limit,
            "repos_with_prs": run.repos,
            "list_limit_per_repo": SINCE_LIST_LIMIT,
        }));
        for s in run.specs {
            if !specs.contains(&s) {
                specs.push(s);
            }
        }
    }

    let mut pr_reports: Vec<JsonValue> = Vec::new();
    let mut not_touched: Vec<JsonValue> = Vec::new();
    let mut deleted_total = 0usize;
    let mut renamed_total = 0usize;
    let mut unclaimed_total = 0usize;
    let mut touched_total: BTreeSet<String> = BTreeSet::new();

    for spec in &specs {
        let map_repo = map_repo_for(spec, &gh.slugs);
        if !index_maps_repo(&index, &map_repo) {
            errors.push(json!({
                "error": "repo_not_in_feature_map",
                "pr": spec.label(),
                "repo": spec.repo,
            }));
            continue;
        }
        match fetch_pr(spec) {
            Ok((meta, files)) => {
                let tree = if folders_with_removals(&records, &map_repo, &files).is_empty() {
                    None
                } else {
                    meta.head_sha
                        .as_deref()
                        .and_then(|sha| head_tree(ws, &map_repo, &spec.slug(), sha))
                };
                let f = pr_findings(
                    &index,
                    &records,
                    &map_repo,
                    &files,
                    &extra_ignore,
                    tree.as_ref(),
                );
                deleted_total += f.deleted_but_claimed.len();
                renamed_total += f.renamed_claimed.len();
                unclaimed_total += f.unclaimed.len();
                touched_total.extend(f.touched.keys().cloned());
                if opts.since.is_some() {
                    if let Some(merged_at) = &meta.merged_at {
                        for (fid, (_, rec)) in &f.touched {
                            let abs = records
                                .iter()
                                .find(|r| &r.id == fid)
                                .map(|r| r.record_abs.clone())
                                .unwrap_or_else(|| ws.root.join(rec));
                            let Ok(mtime) = fs::metadata(&abs).and_then(|m| m.modified()) else {
                                continue;
                            };
                            if record_untouched(mtime, merged_at) {
                                not_touched.push(json!({
                                    "feature": fid,
                                    "merged_at": merged_at,
                                    "pr": spec.label(),
                                    "record": rec,
                                }));
                            }
                        }
                    }
                }
                pr_reports.push(findings_json(spec, &map_repo, &meta, files.len(), &f));
            }
            Err(class) => {
                errors.push(json!({"pr": spec.label(), "repo": spec.repo, "error": class}))
            }
        }
    }

    let missing_count = paths_report.as_ref().map(|p| p.missing.len()).unwrap_or(0);
    let off_count = paths_report
        .as_ref()
        .map(|p| p.off_default.len())
        .unwrap_or(0);
    let strict_fail = missing_count > 0 || deleted_total > 0;

    let paths_json = paths_report.as_ref().map(|p| {
        json!({
            "checked_paths": p.checked_paths,
            "checked_repos": p.checked,
            "files_off_default": p.off_default,
            "files_off_default_count": p.off_default.len(),
            "missing": p.missing,
            "missing_count": p.missing.len(),
            "records_checked": p.records,
            "unchecked": p.unchecked,
        })
    });

    let doc = json!({
        "workspace": ws.title,
        "errors": errors,
        "paths": paths_json,
        "prs": pr_reports,
        "records_not_touched": opts.since.as_ref().map(|_| &not_touched),
        "records_not_touched_note": opts.since.as_ref().map(|_| MTIME_NOTE),
        "since": opts.since,
        "since_run": since_info,
        "summary": {
            "deleted_but_claimed": deleted_total,
            "files_off_default": off_count,
            "missing_paths": missing_count,
            "prs_reported": pr_reports.len(),
            "records_not_touched": not_touched.len(),
            "renamed_claimed": renamed_total,
            "strict_fail": strict_fail,
            "touched_features": touched_total.len(),
            "unchecked_repos": paths_report.as_ref().map(|p| p.unchecked.len()).unwrap_or(0),
            "unclaimed_source": unclaimed_total,
        },
    });
    Ok((doc, strict_fail))
}

fn s(v: &JsonValue) -> &str {
    v.as_str().unwrap_or("")
}

fn print_human(doc: &JsonValue) {
    println!("feature-map audit ({})", s(&doc["workspace"]));
    if let Some(p) = doc["paths"].as_object() {
        let checked = p["checked_repos"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let local = checked
            .iter()
            .filter(|c| s(&c["method"]) == "local")
            .count();
        let remote = checked.len().saturating_sub(local);
        let missing = p["missing"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let off = p["files_off_default"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let unchecked = p["unchecked"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        println!(
            "paths: {} records, {} paths checked in {} repos ({} local, {} github), {} missing, {} files_off_default, {} repos unchecked",
            p["records_checked"],
            p["checked_paths"],
            checked.len(),
            local,
            remote,
            missing.len(),
            off.len(),
            unchecked.len()
        );
        for m in missing {
            println!(
                "  missing  {}  {}:{}",
                s(&m["feature"]),
                s(&m["repo"]),
                s(&m["path"])
            );
        }
        for u in unchecked {
            println!(
                "  unchecked  {} ({} paths): {}",
                s(&u["repo"]),
                u["paths"],
                s(&u["reason"])
            );
        }
    }
    if let Some(prs) = doc["prs"].as_array() {
        for pr in prs {
            let state = pr["merged_at"]
                .as_str()
                .map(|m| format!("merged {}", m))
                .unwrap_or_else(|| s(&pr["state"]).to_lowercase());
            println!(
                "pr {} ({}) {} files: {}",
                s(&pr["pr"]),
                state,
                pr["files_changed"],
                s(&pr["title"])
            );
            let empty = Vec::new();
            let dbc = pr["deleted_but_claimed"].as_array().unwrap_or(&empty);
            println!("  deleted_but_claimed: {}", dbc.len());
            for d in dbc {
                println!(
                    "    {}  {}:{} ({}, {} in {})",
                    s(&d["feature"]),
                    s(&pr["repo"]),
                    s(&d["path"]),
                    s(&d["how"]),
                    s(&d["kind"]),
                    s(&d["record"])
                );
            }
            let touched = pr["touched_features"].as_array().unwrap_or(&empty);
            if !touched.is_empty() {
                let list: Vec<String> = touched
                    .iter()
                    .map(|t| format!("{} ({})", s(&t["feature"]), t["files"]))
                    .collect();
                println!("  touched_features: {}", list.join(", "));
            }
            let unclaimed = pr["unclaimed_source"].as_array().unwrap_or(&empty);
            if !unclaimed.is_empty() {
                let list: Vec<&str> = unclaimed.iter().filter_map(JsonValue::as_str).collect();
                println!("  unclaimed_source: {}", list.join(", "));
            }
        }
    }
    if let Some(errs) = doc["errors"].as_array() {
        for e in errs {
            println!("  error: {}", e);
        }
    }
}

pub fn run(args: AuditArgs) -> Result<i32> {
    let ws = args.workspace.resolve()?;
    let opts = AuditOpts {
        paths: args.paths,
        prs: args.prs,
        since: args.since,
        max_prs: args.max_prs,
        remote: args.remote,
        fetch: args.fetch,
        org: args.org,
        gh_timeout: args.gh_timeout,
    };
    let (doc, strict_fail) = execute_audit(&ws, &opts)?;
    if args.json {
        println!("{}", serde_json::to_string_pretty(&doc)?);
    } else {
        print_human(&doc);
    }
    Ok(if args.strict && strict_fail { 2 } else { 0 })
}
