//! `feature-map sync-checks`: sync check outcomes from GitHub Actions workflow
//! runs into feature-map `last_check` frontmatter.
//!
//! Hard invariants:
//! - Never invents a check or a result. Skips inconclusive runs (`cancelled`,
//!   `skipped`, `neutral`, `stale`), PR-branch runs (unless `--branch "*"`),
//!   and runs whose target job was `skipped`.
//! - Uses unlinked `tempfile::tempfile()` + bounded timeout so a lingering child
//!   never hangs on stdout pipe FDs.
//! - Rejects secrets and signed URLs before writing.

use crate::graph::load_graph;
use crate::index::rebuild_index_if_changed;
use crate::records::{
    atomic_write, by_shape_re, evidence_link_problem, get_str, get_val, has_secret_shape,
    load_record, record_paths, rewrite_record,
};
use crate::workspace::{Workspace, WorkspaceArgs};
use anyhow::{bail, Result};
use chrono::{DateTime, Utc};
use clap::Args;
use regex::Regex;
use serde_json::{json, Value as JsonValue};
use serde_yaml::Value as YamlValue;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const MAX_GH_STDOUT: u64 = 4 * 1024 * 1024;
const DEFAULT_GH_TIMEOUT_SECS: u64 = 15;
const DEFAULT_GH_ACTOR: &str = "github-actions";
const MAX_JOB_INSPECT_RUNS: usize = 5;

const FAIL_CONCLUSIONS: &[&str] = &["failure", "timed_out", "startup_failure", "action_required"];
const SKIP_REPO_WORDS: &[&str] = &[
    "in",
    "the",
    "a",
    "an",
    "on",
    "from",
    "of",
    "for",
    "and",
    "or",
    "job",
    "via",
    "with",
    "file",
    "run",
    "workflow",
    "action",
    "actions",
    "github",
    "repo",
    "that",
    "this",
    "each",
    "every",
    "ci",
    "prod",
    "production",
    "staging",
    "dev",
    "local",
    "main",
    "master",
    "parallel",
    "background",
    "real-time",
    "end-to-end",
    "dry-run",
    "read-only",
    "by-hand",
    "self-hosted",
    "in-place",
    "a-b",
    "built-in",
    "one-off",
];
const SKIP_JOB_WORDS: &[&str] = &[
    "is", "to", "on", "in", "runs", "that", "from", "for", "of", "with", "the", "a", "an", "at",
    "by", "or", "and", "passed", "failed", "status", "result", "history", "run",
];
const NON_REPO_EXTS: &[&str] = &[
    ".yml", ".yaml", ".md", ".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".rs", ".py", ".sh",
    ".json", ".toml", ".html", ".css", ".txt", ".log", ".lock", ".sql",
];

#[derive(Debug, Args)]
pub struct SyncChecksArgs {
    /// Branch filter for GitHub Actions runs (default: "main"; pass "*" to allow any branch)
    #[arg(long, default_value = "main")]
    pub branch: String,

    /// Default GitHub org/owner when a repo has no configured GitHub slug
    #[arg(long, env = "FEATURE_MAP_GITHUB_ORG")]
    pub org: Option<String>,

    /// Sync only one specific GitHub Actions run URL (fast mode for hooks)
    #[arg(long, value_name = "URL")]
    pub run_url: Option<String>,

    /// Restrict batch sync to one repo name
    #[arg(long)]
    pub repo: Option<String>,

    /// Restrict batch sync to one feature id
    #[arg(long)]
    pub feature: Option<String>,

    /// Actor override written to `last_check.by`
    #[arg(long)]
    pub by: Option<String>,

    /// Per-call timeout in seconds for `gh` subprocesses
    #[arg(long, env = "FEATURE_MAP_GH_TIMEOUT_SECS", default_value_t = DEFAULT_GH_TIMEOUT_SECS)]
    pub gh_timeout: u64,

    /// Rebuild index.json when any record changes
    #[arg(long)]
    pub reindex: bool,

    /// Report matched outcomes without modifying records
    #[arg(long)]
    pub dry_run: bool,

    /// Emit one JSON summary object
    #[arg(long)]
    pub json: bool,

    #[command(flatten)]
    pub workspace: WorkspaceArgs,
}

#[derive(Debug, Clone)]
pub struct SyncChecksOpts {
    pub branch: String,
    pub org: Option<String>,
    pub run_url: Option<String>,
    pub repo: Option<String>,
    pub feature: Option<String>,
    pub by: Option<String>,
    pub gh_timeout: u64,
    pub reindex: bool,
    pub dry_run: bool,
}

fn explicit_wf_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?:\.github/workflows/|gh\s+workflow\s+run\s+)([A-Za-z0-9._-]+\.ya?ml)")
            .unwrap()
    })
}

fn bare_wf_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b([A-Za-z0-9][A-Za-z0-9._-]*\.ya?ml)\b").unwrap())
}

fn in_repo_colon_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)\bin\s+`?([a-z0-9][a-z0-9._-]*)`?:").unwrap())
}

fn in_repo_bare_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)\bin\s+`?([a-z0-9][a-z0-9._-]*)`?\b").unwrap())
}

fn repo_before_wf_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)\b([a-z0-9][a-z0-9._-]*)\s+\.github/workflows/").unwrap())
}

fn job_name_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?i)\bjob\s+[`"']?([A-Za-z0-9][A-Za-z0-9._-]*)[`"']?"#).unwrap()
    })
}

fn run_url_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^https://github\.com/([A-Za-z0-9][A-Za-z0-9._-]*)/([A-Za-z0-9][A-Za-z0-9._-]*)/actions/runs/(\d+)(?:/.*)?$").unwrap()
    })
}

fn is_non_workflow_yaml(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "feature-map.yaml"
            | "ignore.yaml"
            | "pnpm-lock.yaml"
            | "pnpm-workspace.yaml"
            | "docker-compose.yml"
            | "docker-compose.yaml"
            | "config.yaml"
            | "config.yml"
    )
}

fn is_file_like_token(tok: &str) -> bool {
    NON_REPO_EXTS.iter().any(|ext| tok.ends_with(ext))
}

pub fn extract_workflows(check_name: &str, run_text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for cap in explicit_wf_re().captures_iter(run_text) {
        let wf = cap[1].to_string();
        if !out.contains(&wf) {
            out.push(wf);
        }
    }
    if out.is_empty() {
        for hay in [run_text, check_name] {
            for cap in bare_wf_re().captures_iter(hay) {
                let wf = cap[1].to_string();
                if !is_non_workflow_yaml(&wf) && !out.contains(&wf) {
                    out.push(wf);
                }
            }
        }
    }
    out
}

fn extract_target_job(check_name: &str, run_text: &str) -> Option<String> {
    for hay in [run_text, check_name] {
        for cap in job_name_re().captures_iter(hay) {
            let raw = cap[1].trim_end_matches('.');
            let lower = raw.to_ascii_lowercase();
            if !lower.is_empty() && !SKIP_JOB_WORDS.contains(&lower.as_str()) {
                return Some(raw.to_string());
            }
        }
    }
    None
}

fn resolve_repo(
    run_text: &str,
    primary: &str,
    repos: &[String],
    known_repos: &HashSet<String>,
    default_repo: Option<&str>,
) -> Option<String> {
    for cap in in_repo_colon_re().captures_iter(run_text) {
        let r = cap[1].trim_end_matches('.').to_ascii_lowercase();
        if !r.is_empty() && !SKIP_REPO_WORDS.contains(&r.as_str()) && !is_file_like_token(&r) {
            return Some(r);
        }
    }
    for cap in in_repo_bare_re().captures_iter(run_text) {
        let r = cap[1].trim_end_matches('.').to_ascii_lowercase();
        if r.is_empty() || SKIP_REPO_WORDS.contains(&r.as_str()) || is_file_like_token(&r) {
            continue;
        }
        if known_repos.contains(&r) || repos.iter().any(|cr| cr.eq_ignore_ascii_case(&r)) {
            return Some(r);
        }
    }
    for cap in in_repo_bare_re().captures_iter(run_text) {
        let r = cap[1].trim_end_matches('.').to_ascii_lowercase();
        if r.is_empty() || SKIP_REPO_WORDS.contains(&r.as_str()) || is_file_like_token(&r) {
            continue;
        }
        if r.contains('-') || r.contains('_') {
            return Some(r);
        }
    }
    for cap in repo_before_wf_re().captures_iter(run_text) {
        let r = cap[1].trim_end_matches('.').to_ascii_lowercase();
        if !r.is_empty() && !SKIP_REPO_WORDS.contains(&r.as_str()) && !is_file_like_token(&r) {
            return Some(r);
        }
    }
    let lower = run_text.to_ascii_lowercase();
    let mut card_repos: Vec<String> = repos
        .iter()
        .map(|r| r.trim().to_ascii_lowercase())
        .filter(|r| !r.is_empty())
        .collect();
    card_repos.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    for rl in card_repos {
        if lower.contains(&rl) {
            return Some(rl);
        }
    }
    let pl = primary.trim().to_ascii_lowercase();
    if !pl.is_empty() {
        Some(pl)
    } else {
        default_repo.map(|s| s.to_ascii_lowercase())
    }
}

fn normalize_utc_second(raw: &str) -> Option<(String, DateTime<Utc>)> {
    let dt = DateTime::parse_from_rfc3339(raw.trim())
        .ok()?
        .with_timezone(&Utc);
    let formatted = dt.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let truncated = DateTime::parse_from_rfc3339(&formatted)
        .ok()?
        .with_timezone(&Utc);
    Some((formatted, truncated))
}

fn is_decisive_conclusion(conclusion: &str) -> bool {
    let c = conclusion.to_ascii_lowercase();
    c == "success" || FAIL_CONCLUSIONS.contains(&c.as_str())
}

fn is_pr_event(event: &str) -> bool {
    matches!(
        event.to_ascii_lowercase().as_str(),
        "pull_request" | "pull_request_target" | "merge_group"
    )
}

fn is_release_tag(branch: &str) -> bool {
    let b = branch.trim();
    b.starts_with('v') && b.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
}

fn is_run_allowed_for_branch(branch: &str, event: &str, branch_filter: &str) -> bool {
    if branch_filter == "*" {
        return true;
    }
    if is_pr_event(event) {
        return false;
    }
    if branch == branch_filter || (branch_filter == "main" && branch == "master") {
        return true;
    }
    is_release_tag(branch)
}

pub fn filter_eligible_runs<'a>(runs: &'a [JsonValue], branch_filter: &str) -> Vec<&'a JsonValue> {
    let decisive: Vec<&JsonValue> = runs
        .iter()
        .filter(|r| {
            let c = r
                .get("conclusion")
                .and_then(JsonValue::as_str)
                .unwrap_or("");
            is_decisive_conclusion(c)
        })
        .collect();

    if branch_filter == "*" {
        return decisive;
    }

    let mut branch_runs = Vec::new();
    let mut tag_runs = Vec::new();

    for r in decisive {
        let event = r.get("event").and_then(JsonValue::as_str).unwrap_or("");
        if is_pr_event(event) {
            continue;
        }
        let branch = r
            .get("headBranch")
            .or_else(|| r.get("head_branch"))
            .and_then(JsonValue::as_str)
            .unwrap_or("");
        if branch == branch_filter || (branch_filter == "main" && branch == "master") {
            branch_runs.push(r);
        } else if is_release_tag(branch) {
            tag_runs.push(r);
        }
    }

    if !branch_runs.is_empty() {
        branch_runs
    } else {
        tag_runs
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum JobEval {
    Decisive { result: String, conclusion: String },
    PassThrough,
    Skipped,
}

fn job_matches_target(job_name: &str, target: &str) -> bool {
    let jl = job_name.trim().to_ascii_lowercase();
    let tl = target.trim().to_ascii_lowercase();
    if jl.is_empty() || tl.is_empty() {
        return false;
    }
    jl == tl
        || jl.starts_with(&format!("{tl} "))
        || jl.starts_with(&format!("{tl}("))
        || jl.starts_with(&format!("{tl}:"))
        || jl.starts_with(&format!("{tl}/"))
        || jl.ends_with(&format!("/ {tl}"))
        || jl.ends_with(&format!("/{tl}"))
}

fn eval_job_subset(matched: &[&JsonValue]) -> JobEval {
    if matched.is_empty() {
        return JobEval::Skipped;
    }
    let mut all_success = true;
    for job in matched {
        let conc = job
            .get("conclusion")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        if FAIL_CONCLUSIONS.contains(&conc.as_str()) {
            return JobEval::Decisive {
                result: "fail".to_string(),
                conclusion: conc,
            };
        }
        if conc != "success" {
            all_success = false;
        }
    }
    if all_success {
        JobEval::Decisive {
            result: "pass".to_string(),
            conclusion: "success".to_string(),
        }
    } else {
        JobEval::Skipped
    }
}

fn evaluate_run_jobs(
    jobs_doc: &JsonValue,
    target_job: Option<&str>,
    run_event: &str,
    mentions_dispatch: bool,
    mentions_canary: bool,
) -> JobEval {
    let jobs = jobs_doc
        .get("jobs")
        .and_then(JsonValue::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    if let Some(target) = target_job {
        let matched: Vec<&JsonValue> = jobs
            .iter()
            .filter(|j| {
                j.get("name")
                    .and_then(JsonValue::as_str)
                    .is_some_and(|n| job_matches_target(n, target))
            })
            .collect();
        return eval_job_subset(&matched);
    }

    if mentions_canary {
        let canary_jobs: Vec<&JsonValue> = jobs
            .iter()
            .filter(|j| {
                j.get("name")
                    .and_then(JsonValue::as_str)
                    .is_some_and(|n| n.to_ascii_lowercase().contains("canary"))
            })
            .collect();
        if !canary_jobs.is_empty() {
            return eval_job_subset(&canary_jobs);
        }
    }

    if mentions_dispatch && !run_event.eq_ignore_ascii_case("workflow_dispatch") && !jobs.is_empty()
    {
        let all_skipped = jobs.iter().all(|j| {
            j.get("conclusion")
                .and_then(JsonValue::as_str)
                .is_some_and(|c| c.eq_ignore_ascii_case("skipped"))
        });
        let gated_job_skipped = jobs.iter().any(|j| {
            let name = j
                .get("name")
                .and_then(JsonValue::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            let conc = j
                .get("conclusion")
                .and_then(JsonValue::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            conc == "skipped"
                && (name.contains("canary") || name.contains("live") || name.contains("dispatch"))
        });
        if all_skipped || gated_job_skipped {
            return JobEval::Skipped;
        }
    }

    JobEval::PassThrough
}

fn run_gh_json(args: &[&str], timeout_secs: u64) -> std::result::Result<JsonValue, String> {
    let mut tmp = tempfile::tempfile().map_err(|e| format!("tempfile: {e}"))?;
    let tmp_out = tmp.try_clone().map_err(|e| format!("clone: {e}"))?;
    let mut child = Command::new("gh")
        .args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::from(tmp_out))
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "gh_unavailable".to_string())?;
    let deadline = if timeout_secs == 0 {
        None
    } else {
        Some(Instant::now() + Duration::from_secs(timeout_secs))
    };
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if deadline.is_some_and(|d| Instant::now() >= d) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("timeout".to_string());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("wait_error".to_string());
            }
        }
    };
    if !status.success() {
        return Err(format!("gh exit {}", status.code().unwrap_or(-1)));
    }
    tmp.seek(SeekFrom::Start(0))
        .map_err(|e| format!("seek: {e}"))?;
    let mut buf = Vec::new();
    let _ = tmp.take(MAX_GH_STDOUT).read_to_end(&mut buf);
    serde_json::from_slice(&buf).map_err(|_| "invalid_json".to_string())
}

#[derive(Debug, Clone)]
struct Candidate {
    feature_id: String,
    record_path: PathBuf,
    check_name: String,
    repo: String,
    workflow: String,
    target_job: Option<String>,
    mentions_dispatch: bool,
    mentions_canary: bool,
    existing_result: String,
    existing_at: String,
    existing_by: String,
    existing_evidence: String,
}

impl Candidate {
    fn needs_job_inspection(&self, run_event: &str) -> bool {
        self.target_job.is_some()
            || (self.mentions_dispatch && !run_event.eq_ignore_ascii_case("workflow_dispatch"))
            || (self.mentions_canary
                && !matches!(
                    run_event.to_ascii_lowercase().as_str(),
                    "workflow_dispatch" | "schedule"
                ))
    }
}

#[derive(Debug, Clone)]
struct GhRunSummary {
    database_id: Option<u64>,
    result: String,
    conclusion: String,
    url: String,
    updated_at: String,
    branch: String,
    event: String,
}

#[derive(Debug, Clone)]
enum WorkflowRunsLookup {
    Ok(Vec<GhRunSummary>),
    Error(String),
}

#[derive(Debug, Clone)]
struct ChosenOutcome {
    record_path: PathBuf,
    check_name: String,
    repo: String,
    workflow: String,
    by: String,
    result: String,
    conclusion: String,
    url: String,
    occurred_at: String,
    occurred_ts: Option<DateTime<Utc>>,
    branch: String,
    event: String,
    existing_result: String,
    existing_at: String,
    existing_by: String,
    existing_evidence: String,
}

fn is_newer_outcome(cand: &ChosenOutcome, prev: &ChosenOutcome) -> bool {
    match (cand.occurred_ts, prev.occurred_ts) {
        (Some(c), Some(p)) => c > p,
        (Some(_), None) => true,
        (None, Some(_)) => false,
        (None, None) => cand.occurred_at > prev.occurred_at,
    }
}

fn should_update_record(chosen: &ChosenOutcome) -> bool {
    if chosen.existing_result.is_empty() || chosen.existing_at.is_empty() {
        return true;
    }
    let existing_ts = DateTime::parse_from_rfc3339(chosen.existing_at.trim())
        .ok()
        .map(|dt| dt.with_timezone(&Utc));

    if let (Some(cand_ts), Some(exist_ts)) = (chosen.occurred_ts, existing_ts) {
        if cand_ts < exist_ts {
            return false;
        }
        if cand_ts == exist_ts {
            return chosen.existing_result != chosen.result
                || chosen.existing_evidence != chosen.url
                || chosen.existing_by != chosen.by;
        }
        return chosen.url.is_empty()
            || chosen.existing_evidence != chosen.url
            || chosen.existing_result != chosen.result;
    }

    chosen.url.is_empty()
        || chosen.existing_evidence != chosen.url
        || chosen.existing_result != chosen.result
}

fn load_candidates(
    features_dir: &Path,
    known_repos: &HashSet<String>,
    default_repo: Option<&str>,
) -> Vec<Candidate> {
    let mut out = Vec::new();
    for path in record_paths(features_dir) {
        let Ok((fm, _)) = load_record(&path) else {
            continue;
        };
        if get_str(&fm, "status") == Some("retired") {
            continue;
        }
        let Some(YamlValue::Sequence(checks_seq)) = get_val(&fm, "checks") else {
            continue;
        };
        let fid = get_str(&fm, "id").map(str::to_string).unwrap_or_else(|| {
            path.file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default()
        });
        if fid.is_empty() {
            continue;
        }
        let primary = get_str(&fm, "primary_repo").unwrap_or("").to_string();
        let mut repos = Vec::new();
        if let Some(YamlValue::Sequence(rseq)) = get_val(&fm, "repos") {
            for r in rseq {
                if let Some(rs) = r.as_str() {
                    repos.push(rs.trim().to_string());
                }
            }
        }
        let existing_lc = get_val(&fm, "last_check").and_then(|v| v.as_mapping());
        let existing_result = existing_lc
            .and_then(|m| get_str(m, "result"))
            .unwrap_or("")
            .to_string();
        let existing_at = existing_lc
            .and_then(|m| get_str(m, "at"))
            .unwrap_or("")
            .to_string();
        let existing_by = existing_lc
            .and_then(|m| get_str(m, "by"))
            .unwrap_or("")
            .to_string();
        let existing_evidence = existing_lc
            .and_then(|m| get_str(m, "evidence"))
            .unwrap_or("")
            .to_string();

        for item in checks_seq {
            let Some(cm) = item.as_mapping() else {
                continue;
            };
            let (Some(cname), Some(run_text)) = (get_str(cm, "name"), get_str(cm, "run")) else {
                continue;
            };
            let wfs = extract_workflows(cname, run_text);
            if wfs.is_empty() {
                continue;
            }
            let Some(repo) = resolve_repo(run_text, &primary, &repos, known_repos, default_repo)
            else {
                continue;
            };
            let target_job = extract_target_job(cname, run_text);
            let mentions_dispatch = run_text.to_ascii_lowercase().contains("workflow_dispatch");
            let mentions_canary = cname.to_ascii_lowercase().contains("canary")
                || run_text.to_ascii_lowercase().contains("canary");
            for wf in wfs {
                out.push(Candidate {
                    feature_id: fid.clone(),
                    record_path: path.clone(),
                    check_name: cname.to_string(),
                    repo: repo.clone(),
                    workflow: wf,
                    target_job: target_job.clone(),
                    mentions_dispatch,
                    mentions_canary,
                    existing_result: existing_result.clone(),
                    existing_at: existing_at.clone(),
                    existing_by: existing_by.clone(),
                    existing_evidence: existing_evidence.clone(),
                });
            }
        }
    }
    out
}

fn parse_gh_run_summaries(runs: &[&JsonValue]) -> Vec<GhRunSummary> {
    runs.iter()
        .map(|r| {
            let conc = r
                .get("conclusion")
                .and_then(JsonValue::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            let result = if conc == "success" { "pass" } else { "fail" }.to_string();
            GhRunSummary {
                database_id: r.get("databaseId").and_then(JsonValue::as_u64),
                result,
                conclusion: conc,
                url: r
                    .get("url")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_string(),
                updated_at: r
                    .get("updatedAt")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_string(),
                branch: r
                    .get("headBranch")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_string(),
                event: r
                    .get("event")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_string(),
            }
        })
        .collect()
}

fn fetch_eligible_workflow_runs(
    slug: &str,
    workflow: &str,
    branch_filter: &str,
    timeout_secs: u64,
    cache: &mut HashMap<(String, String, String), WorkflowRunsLookup>,
) -> WorkflowRunsLookup {
    let key = (
        slug.to_string(),
        workflow.to_string(),
        branch_filter.to_string(),
    );
    if let Some(hit) = cache.get(&key) {
        return hit.clone();
    }

    let lookup = if branch_filter == "*" {
        match run_gh_json(
            &[
                "run",
                "list",
                "-R",
                slug,
                "--workflow",
                workflow,
                "--status",
                "completed",
                "--limit",
                "10",
                "--json",
                "conclusion,updatedAt,url,headBranch,event,databaseId",
            ],
            timeout_secs,
        ) {
            Err(reason) => WorkflowRunsLookup::Error(reason),
            Ok(val) => {
                let runs = val.as_array().cloned().unwrap_or_default();
                let eligible = filter_eligible_runs(&runs, "*");
                WorkflowRunsLookup::Ok(parse_gh_run_summaries(&eligible))
            }
        }
    } else {
        match run_gh_json(
            &[
                "run",
                "list",
                "-R",
                slug,
                "--workflow",
                workflow,
                "--branch",
                branch_filter,
                "--status",
                "completed",
                "--limit",
                "10",
                "--json",
                "conclusion,updatedAt,url,headBranch,event,databaseId",
            ],
            timeout_secs,
        ) {
            Err(reason) => WorkflowRunsLookup::Error(reason),
            Ok(val) => {
                let runs = val.as_array().cloned().unwrap_or_default();
                let eligible = filter_eligible_runs(&runs, branch_filter);
                if !eligible.is_empty() {
                    WorkflowRunsLookup::Ok(parse_gh_run_summaries(&eligible))
                } else {
                    match run_gh_json(
                        &[
                            "run",
                            "list",
                            "-R",
                            slug,
                            "--workflow",
                            workflow,
                            "--status",
                            "completed",
                            "--limit",
                            "10",
                            "--json",
                            "conclusion,updatedAt,url,headBranch,event,databaseId",
                        ],
                        timeout_secs,
                    ) {
                        Err(reason) => WorkflowRunsLookup::Error(reason),
                        Ok(val2) => {
                            let runs2 = val2.as_array().cloned().unwrap_or_default();
                            let eligible2 = filter_eligible_runs(&runs2, branch_filter);
                            WorkflowRunsLookup::Ok(parse_gh_run_summaries(&eligible2))
                        }
                    }
                }
            }
        }
    };

    cache.insert(key, lookup.clone());
    lookup
}

fn fetch_run_jobs_cached(
    slug: &str,
    run_id: u64,
    timeout_secs: u64,
    jobs_cache: &mut HashMap<(String, u64), std::result::Result<JsonValue, String>>,
) -> std::result::Result<JsonValue, String> {
    let key = (slug.to_string(), run_id);
    if let Some(hit) = jobs_cache.get(&key) {
        return hit.clone();
    }
    let endpoint = format!("repos/{slug}/actions/runs/{run_id}/jobs");
    let res = run_gh_json(&["api", &endpoint], timeout_secs);
    jobs_cache.insert(key, res.clone());
    res
}

pub fn parse_run_url(url: &str) -> Option<(String, String, String)> {
    let caps = run_url_re().captures(url.trim())?;
    Some((
        caps[1].to_string(),
        caps[2].to_ascii_lowercase(),
        caps[3].to_string(),
    ))
}

pub fn execute_sync_checks(ws: &Workspace, opts: &SyncChecksOpts) -> Result<JsonValue> {
    if let Some(ref b) = opts.by {
        if !by_shape_re().is_match(b) || has_secret_shape(b) {
            bail!("refused: --by must be a short name with no spaces");
        }
    }
    if !ws.features_dir.is_dir() {
        bail!("missing features dir: {}", ws.features_dir.display());
    }

    let repo_filter = opts
        .repo
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let feature_filter = opts
        .feature
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let mut by_feature: BTreeMap<String, ChosenOutcome> = BTreeMap::new();
    let mut skipped: Vec<JsonValue> = Vec::new();
    let mut errors: Vec<JsonValue> = Vec::new();
    let unique_workflows: usize;

    let graph = load_graph(ws, None);
    let known_repos: HashSet<String> = graph
        .nodes
        .values()
        .filter(|n| n.kind == "repo")
        .filter_map(|n| n.repo_name.as_deref())
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    let (slugs, default_org) = ws.github_slugs(opts.org.as_deref());
    let mut candidates =
        load_candidates(&ws.features_dir, &known_repos, ws.default_repo.as_deref());
    if let Some(ref rfl) = repo_filter {
        candidates.retain(|c| c.repo == *rfl);
    }
    if let Some(ffl) = feature_filter {
        candidates.retain(|c| c.feature_id == ffl);
    }

    let gh_actor = opts.by.as_deref().unwrap_or(DEFAULT_GH_ACTOR).to_string();

    if let Some(ref raw_url) = opts.run_url {
        if let Some(prob) = evidence_link_problem(raw_url) {
            bail!("refused: {prob}");
        }
        let Some((owner, repo, run_id_str)) = parse_run_url(raw_url) else {
            bail!("refused: invalid GitHub Actions run URL");
        };
        let slug = format!("{owner}/{repo}");
        let endpoint = format!("repos/{slug}/actions/runs/{run_id_str}");
        let doc = run_gh_json(&["api", &endpoint], opts.gh_timeout)
            .map_err(|e| anyhow::anyhow!("failed to fetch run {endpoint}: {e}"))?;
        let status = doc
            .get("status")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let conc = doc
            .get("conclusion")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let wf_path = doc.get("path").and_then(JsonValue::as_str).unwrap_or("");
        let wf_file = wf_path.rsplit('/').next().unwrap_or("").to_string();
        let html_url = doc
            .get("html_url")
            .and_then(JsonValue::as_str)
            .unwrap_or(raw_url)
            .to_string();
        let updated_at = doc
            .get("updated_at")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_string();
        let branch = doc
            .get("head_branch")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_string();
        let event = doc
            .get("event")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_string();
        unique_workflows = usize::from(!wf_file.is_empty());

        if status == "completed"
            && is_decisive_conclusion(&conc)
            && is_run_allowed_for_branch(&branch, &event, &opts.branch)
        {
            let mut jobs_cache: HashMap<(String, u64), std::result::Result<JsonValue, String>> =
                HashMap::new();
            let run_id_num = run_id_str.parse::<u64>().ok();
            let default_result = if conc == "success" { "pass" } else { "fail" }.to_string();
            let (occurred_at, occurred_ts) = normalize_utc_second(&updated_at)
                .map(|(s, dt)| (s, Some(dt)))
                .unwrap_or_else(|| (updated_at.clone(), None));

            for cand in candidates {
                if cand.repo != repo || !cand.workflow.eq_ignore_ascii_case(&wf_file) {
                    continue;
                }
                let (final_result, final_conc) = if cand.needs_job_inspection(&event) {
                    let Some(rid) = run_id_num else {
                        continue;
                    };
                    match fetch_run_jobs_cached(&slug, rid, opts.gh_timeout, &mut jobs_cache) {
                        Ok(jdoc) => match evaluate_run_jobs(
                            &jdoc,
                            cand.target_job.as_deref(),
                            &event,
                            cand.mentions_dispatch,
                            cand.mentions_canary,
                        ) {
                            JobEval::Decisive { result, conclusion } => (result, conclusion),
                            JobEval::PassThrough => (default_result.clone(), conc.clone()),
                            JobEval::Skipped => {
                                skipped.push(json!({
                                    "feature": cand.feature_id,
                                    "check": cand.check_name,
                                    "repo": cand.repo,
                                    "workflow": cand.workflow,
                                    "status": "job_skipped",
                                }));
                                continue;
                            }
                        },
                        Err(reason) => {
                            skipped.push(json!({
                                "feature": cand.feature_id,
                                "check": cand.check_name,
                                "repo": cand.repo,
                                "workflow": cand.workflow,
                                "status": "jobs_error",
                                "reason": reason,
                            }));
                            continue;
                        }
                    }
                } else {
                    (default_result.clone(), conc.clone())
                };

                by_feature
                    .entry(cand.feature_id.clone())
                    .or_insert_with(|| ChosenOutcome {
                        record_path: cand.record_path,
                        check_name: cand.check_name,
                        repo: cand.repo,
                        workflow: cand.workflow,
                        by: gh_actor.clone(),
                        result: final_result,
                        conclusion: final_conc,
                        url: html_url.clone(),
                        occurred_at: occurred_at.clone(),
                        occurred_ts,
                        branch: branch.clone(),
                        event: event.clone(),
                        existing_result: cand.existing_result,
                        existing_at: cand.existing_at,
                        existing_by: cand.existing_by,
                        existing_evidence: cand.existing_evidence,
                    });
            }
        }
    } else {
        let mut runs_cache: HashMap<(String, String, String), WorkflowRunsLookup> = HashMap::new();
        let mut jobs_cache: HashMap<(String, u64), std::result::Result<JsonValue, String>> =
            HashMap::new();

        for cand in &candidates {
            let Some(slug) = ws.slug_for(&cand.repo, &slugs, default_org.as_deref()) else {
                skipped.push(json!({
                    "feature": cand.feature_id,
                    "check": cand.check_name,
                    "repo": cand.repo,
                    "workflow": cand.workflow,
                    "status": "no_github_slug",
                }));
                continue;
            };
            match fetch_eligible_workflow_runs(
                &slug,
                &cand.workflow,
                &opts.branch,
                opts.gh_timeout,
                &mut runs_cache,
            ) {
                WorkflowRunsLookup::Error(reason) => {
                    skipped.push(json!({
                        "feature": cand.feature_id,
                        "check": cand.check_name,
                        "repo": cand.repo,
                        "workflow": cand.workflow,
                        "status": "error",
                        "reason": reason,
                    }));
                }
                WorkflowRunsLookup::Ok(runs) if runs.is_empty() => {
                    skipped.push(json!({
                        "feature": cand.feature_id,
                        "check": cand.check_name,
                        "repo": cand.repo,
                        "workflow": cand.workflow,
                        "status": "none",
                    }));
                }
                WorkflowRunsLookup::Ok(runs) => {
                    let mut matched_run: Option<(&GhRunSummary, String, String)> = None;
                    let mut saw_job_skipped = false;
                    let mut last_job_err: Option<String> = None;

                    for run_item in runs.iter().take(MAX_JOB_INSPECT_RUNS) {
                        if !cand.needs_job_inspection(&run_item.event) {
                            matched_run = Some((
                                run_item,
                                run_item.result.clone(),
                                run_item.conclusion.clone(),
                            ));
                            break;
                        }
                        let Some(run_id) = run_item.database_id else {
                            saw_job_skipped = true;
                            continue;
                        };
                        match fetch_run_jobs_cached(&slug, run_id, opts.gh_timeout, &mut jobs_cache)
                        {
                            Ok(jdoc) => match evaluate_run_jobs(
                                &jdoc,
                                cand.target_job.as_deref(),
                                &run_item.event,
                                cand.mentions_dispatch,
                                cand.mentions_canary,
                            ) {
                                JobEval::Decisive { result, conclusion } => {
                                    matched_run = Some((run_item, result, conclusion));
                                    break;
                                }
                                JobEval::PassThrough => {
                                    matched_run = Some((
                                        run_item,
                                        run_item.result.clone(),
                                        run_item.conclusion.clone(),
                                    ));
                                    break;
                                }
                                JobEval::Skipped => {
                                    saw_job_skipped = true;
                                }
                            },
                            Err(reason) => {
                                last_job_err = Some(reason);
                            }
                        }
                    }

                    let Some((chosen_run, result, conclusion)) = matched_run else {
                        if let Some(reason) = last_job_err {
                            skipped.push(json!({
                                "feature": cand.feature_id,
                                "check": cand.check_name,
                                "repo": cand.repo,
                                "workflow": cand.workflow,
                                "status": "jobs_error",
                                "reason": reason,
                            }));
                        } else {
                            skipped.push(json!({
                                "feature": cand.feature_id,
                                "check": cand.check_name,
                                "repo": cand.repo,
                                "workflow": cand.workflow,
                                "status": if saw_job_skipped { "job_skipped" } else { "none" },
                            }));
                        }
                        continue;
                    };

                    let (occurred_at, occurred_ts) = normalize_utc_second(&chosen_run.updated_at)
                        .map(|(s, dt)| (s, Some(dt)))
                        .unwrap_or_else(|| (chosen_run.updated_at.clone(), None));
                    let outcome = ChosenOutcome {
                        record_path: cand.record_path.clone(),
                        check_name: cand.check_name.clone(),
                        repo: cand.repo.clone(),
                        workflow: cand.workflow.clone(),
                        by: gh_actor.clone(),
                        result,
                        conclusion,
                        url: chosen_run.url.clone(),
                        occurred_at,
                        occurred_ts,
                        branch: chosen_run.branch.clone(),
                        event: chosen_run.event.clone(),
                        existing_result: cand.existing_result.clone(),
                        existing_at: cand.existing_at.clone(),
                        existing_by: cand.existing_by.clone(),
                        existing_evidence: cand.existing_evidence.clone(),
                    };

                    let replace = by_feature
                        .get(&cand.feature_id)
                        .is_none_or(|prev| is_newer_outcome(&outcome, prev));
                    if replace {
                        by_feature.insert(cand.feature_id.clone(), outcome);
                    }
                }
            }
        }
        unique_workflows = runs_cache.len();
    }

    let mut recorded: Vec<JsonValue> = Vec::new();
    let mut unchanged = 0usize;
    let mut any_written = false;

    for (fid, chosen) in &by_feature {
        if !chosen.url.is_empty() && evidence_link_problem(&chosen.url).is_some() {
            errors.push(json!({"feature": fid, "error": "rejected_evidence_url"}));
            continue;
        }
        if !should_update_record(chosen) {
            unchanged += 1;
            continue;
        }
        let at = if chosen.occurred_at.len() == 20 && chosen.occurred_at.ends_with('Z') {
            chosen.occurred_at.clone()
        } else {
            Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
        };
        if opts.dry_run {
            recorded.push(json!({
                "feature": fid,
                "check": chosen.check_name,
                "source": "github-actions",
                "by": chosen.by,
                "repo": chosen.repo,
                "workflow": chosen.workflow,
                "result": chosen.result,
                "conclusion": chosen.conclusion,
                "url": chosen.url,
                "updatedAt": at,
                "branch": chosen.branch,
                "event": chosen.event,
                "applied": false,
            }));
            continue;
        }
        let text = match fs::read_to_string(&chosen.record_path) {
            Ok(t) => t,
            Err(e) => {
                errors.push(json!({"feature": fid, "error": e.to_string()}));
                continue;
            }
        };
        let ev = (!chosen.url.is_empty()).then_some(chosen.url.as_str());
        match rewrite_record(&text, &chosen.result, &at, &chosen.by, ev) {
            Ok((out, before, after)) => {
                if let Err(e) = atomic_write(&chosen.record_path, out.as_bytes()) {
                    errors.push(json!({"feature": fid, "error": e.to_string()}));
                    continue;
                }
                any_written = true;
                recorded.push(json!({
                    "feature": fid,
                    "check": chosen.check_name,
                    "source": "github-actions",
                    "by": chosen.by,
                    "repo": chosen.repo,
                    "workflow": chosen.workflow,
                    "result": chosen.result,
                    "conclusion": chosen.conclusion,
                    "status_before": before,
                    "status_after": after,
                    "url": chosen.url,
                    "updatedAt": at,
                    "branch": chosen.branch,
                    "event": chosen.event,
                    "applied": true,
                }));
            }
            Err(e) => {
                errors.push(json!({"feature": fid, "error": e.to_string()}));
            }
        }
    }

    let mut reindexed = false;
    if any_written && opts.reindex {
        reindexed = rebuild_index_if_changed(ws)?;
    }

    let pass_count = recorded
        .iter()
        .filter(|r| r["result"].as_str() == Some("pass"))
        .count();
    let fail_count = recorded
        .iter()
        .filter(|r| r["result"].as_str() == Some("fail"))
        .count();

    Ok(json!({
        "workspace": ws.title,
        "source": "github-actions",
        "branch": opts.branch,
        "dry_run": opts.dry_run,
        "reindexed": reindexed,
        "unique_workflows_queried": unique_workflows,
        "features_matched": by_feature.len(),
        "recorded_count": recorded.len(),
        "unchanged_count": unchanged,
        "pass_count": pass_count,
        "fail_count": fail_count,
        "skipped_count": skipped.len(),
        "error_count": errors.len(),
        "recorded": recorded,
        "skipped": skipped,
        "errors": errors,
    }))
}

pub fn run(args: SyncChecksArgs) -> Result<i32> {
    let ws = args.workspace.resolve()?;
    let opts = SyncChecksOpts {
        branch: args.branch,
        org: args.org,
        run_url: args.run_url,
        repo: args.repo,
        feature: args.feature,
        by: args.by,
        gh_timeout: args.gh_timeout,
        reindex: args.reindex,
        dry_run: args.dry_run,
    };
    let summary = execute_sync_checks(&ws, &opts)?;

    if args.json {
        println!("{}", serde_json::to_string_pretty(&summary)?);
    } else {
        println!(
            "sync-checks ({}{}): workflows={} matched={} recorded={} (pass={}, fail={}) unchanged={} skipped={} errors={}{}",
            ws.title,
            if args.dry_run { " dry-run" } else { "" },
            summary["unique_workflows_queried"],
            summary["features_matched"],
            summary["recorded_count"],
            summary["pass_count"],
            summary["fail_count"],
            summary["unchanged_count"],
            summary["skipped_count"],
            summary["error_count"],
            if summary["reindexed"] == JsonValue::Bool(true) {
                " [reindexed]"
            } else {
                ""
            },
        );
        if let Some(arr) = summary["recorded"].as_array() {
            for r in arr {
                println!(
                    "  [{}] {} <- {}/{} ({}) {}",
                    r["result"].as_str().unwrap_or("?").to_ascii_uppercase(),
                    r["feature"].as_str().unwrap_or("?"),
                    r["repo"].as_str().unwrap_or("?"),
                    r["workflow"].as_str().unwrap_or("?"),
                    r["updatedAt"]
                        .as_str()
                        .unwrap_or("")
                        .chars()
                        .take(10)
                        .collect::<String>(),
                    r["url"].as_str().unwrap_or(""),
                );
            }
        }
    }

    let err_count = summary["error_count"].as_u64().unwrap_or(0);
    Ok(if err_count == 0 { 0 } else { 1 })
}
