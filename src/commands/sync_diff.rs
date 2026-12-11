//! `feature-map sync-diff`: fast, local-only mechanical record updater driven
//! by `git diff --name-status -M <base>..<head>` (or `--staged`).

use crate::commands::annotate::{apply_edits, EditSpec};
use crate::commands::audit::load_records;
use crate::commands::which::{matches_prefix, strip_leading_dot_slash};
use crate::ignore::{ignored, load_ignore_entries};
use crate::index::rebuild_index_if_changed;
use crate::records::{atomic_write, load_record};
use crate::workspace::{infer_repo_slug, normalize_path, rel_slash, Workspace, WorkspaceArgs};
use anyhow::{bail, Result};
use chrono::Utc;
use clap::Args;
use serde_json::{json, Value as JsonValue};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Args)]
pub struct SyncDiffArgs {
    /// Path to the local git checkout or worktree to inspect (defaults to workspace root)
    #[arg(long)]
    pub repo_dir: Option<PathBuf>,

    /// Repository name as written in feature records (defaults to remote/config/folder name)
    #[arg(long)]
    pub repo: Option<String>,

    /// Base git ref to diff against (defaults to origin/main, origin/master, main, or master)
    #[arg(long)]
    pub base: Option<String>,

    /// Head git ref to diff (defaults to HEAD)
    #[arg(long, default_value = "HEAD")]
    pub head: String,

    /// Diff staged index changes (`git diff --cached -M`) instead of `<base>..<head>`
    #[arg(long)]
    pub staged: bool,

    /// Optional label appended to Sync-diff notes
    #[arg(long)]
    pub note_ref: Option<String>,

    /// Stamp `verified_at` and `verified_commit` on every touched record
    #[arg(long)]
    pub stamp_verified: bool,

    /// Write mechanical path rename/delete updates to disk (omit for dry-run)
    #[arg(long)]
    pub apply: bool,

    /// Rebuild index.json when `--apply` modifies any record
    #[arg(long)]
    pub reindex: bool,

    /// Print one JSON object
    #[arg(long)]
    pub json: bool,

    #[command(flatten)]
    pub workspace: WorkspaceArgs,
}

#[derive(Debug, Clone)]
pub struct SyncDiffOpts {
    pub repo_dir: PathBuf,
    pub repo: Option<String>,
    pub base: Option<String>,
    pub head: String,
    pub staged: bool,
    pub note_ref: Option<String>,
    pub stamp_verified: bool,
    pub apply: bool,
    pub reindex: bool,
}

fn git_stdout(repo_dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-c")
        .arg("core.quotepath=false")
        .arg("-C")
        .arg(repo_dir)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

fn resolve_repo_name(ws: &Workspace, repo_dir: &Path, explicit: Option<&str>) -> String {
    if let Some(r) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
        return r.to_ascii_lowercase();
    }
    if let Some((repo, _)) = ws.resolve_file_to_repo(&repo_dir.join("__probe__")) {
        return repo;
    }
    infer_repo_slug(repo_dir)
}

fn resolve_base_ref(repo_dir: &Path, explicit: Option<&str>) -> Option<String> {
    if let Some(b) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(b.to_string());
    }
    for cand in ["origin/main", "origin/master", "main", "master"] {
        if git_stdout(repo_dir, &["rev-parse", "--verify", "--quiet", cand]).is_some() {
            return Some(cand.to_string());
        }
    }
    None
}

fn folder_has_files(repo_dir: &Path, head: &str, staged: bool, folder_prefix: &str) -> bool {
    let trimmed = folder_prefix.trim_end_matches('/');
    if trimmed.is_empty() {
        return true;
    }
    let out = if staged {
        git_stdout(repo_dir, &["ls-files", "--cached", "--", trimmed])
    } else {
        git_stdout(
            repo_dir,
            &["ls-tree", "-r", "--name-only", head, "--", trimmed],
        )
    };
    out.is_some_and(|s| s.lines().any(|l| !l.trim().is_empty()))
}

enum DiffEntry {
    Added(String),
    Modified(String),
    Deleted(String),
    Renamed { old: String, new: String },
}

fn parse_name_status(raw: &str) -> Vec<DiffEntry> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        let Some(status) = cols.first().copied() else {
            continue;
        };
        if status.starts_with('R') && cols.len() >= 3 {
            let old = strip_leading_dot_slash(cols[1].trim()).to_string();
            let new = strip_leading_dot_slash(cols[2].trim()).to_string();
            if !old.is_empty() && !new.is_empty() {
                out.push(DiffEntry::Renamed { old, new });
            }
        } else if status.starts_with('C') && cols.len() >= 3 {
            let new = strip_leading_dot_slash(cols[2].trim()).to_string();
            if !new.is_empty() {
                out.push(DiffEntry::Added(new));
            }
        } else if status.starts_with('D') && cols.len() >= 2 {
            let old = strip_leading_dot_slash(cols[1].trim()).to_string();
            if !old.is_empty() {
                out.push(DiffEntry::Deleted(old));
            }
        } else if status.starts_with('A') && cols.len() >= 2 {
            let new = strip_leading_dot_slash(cols[1].trim()).to_string();
            if !new.is_empty() {
                out.push(DiffEntry::Added(new));
            }
        } else if cols.len() >= 2 {
            let p = strip_leading_dot_slash(cols[1].trim()).to_string();
            if !p.is_empty() {
                out.push(DiffEntry::Modified(p));
            }
        }
    }
    out
}

pub fn execute_sync_diff(ws: &Workspace, opts: &SyncDiffOpts) -> Result<JsonValue> {
    if !opts.repo_dir.is_dir() {
        bail!("--repo-dir does not exist: {}", opts.repo_dir.display());
    }
    let repo = resolve_repo_name(ws, &opts.repo_dir, opts.repo.as_deref());
    let (range, diff_raw) = if opts.staged {
        let Some(raw) = git_stdout(&opts.repo_dir, &["diff", "--cached", "--name-status", "-M"])
        else {
            bail!("git diff --cached failed in {}", opts.repo_dir.display());
        };
        ("staged".to_string(), raw)
    } else {
        let Some(base) = resolve_base_ref(&opts.repo_dir, opts.base.as_deref()) else {
            bail!("could not resolve base ref in {}", opts.repo_dir.display());
        };
        let range = format!("{base}..{}", opts.head);
        let Some(raw) = git_stdout(&opts.repo_dir, &["diff", "--name-status", "-M", &range]) else {
            bail!("git diff failed for {range} in {}", opts.repo_dir.display());
        };
        (range, raw)
    };
    let short_sha = if opts.staged {
        String::new()
    } else {
        git_stdout(&opts.repo_dir, &["rev-parse", "--short=9", &opts.head])
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };
    let today = Utc::now().format("%Y-%m-%d").to_string();
    let ref_label = opts
        .note_ref
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            if short_sha.is_empty() {
                repo.clone()
            } else {
                format!("{repo}@{short_sha}")
            }
        });

    let entries = parse_name_status(&diff_raw);
    let records = load_records(ws);
    let mut extra_ignore: BTreeSet<String> = load_ignore_entries(ws).into_iter().collect();
    if ws.index_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&ws.index_path) {
            if let Ok(doc) = serde_json::from_str::<JsonValue>(&raw) {
                if let Some(arr) = doc
                    .get("features")
                    .and_then(|f| f.get("ignore"))
                    .and_then(|v| v.as_array())
                {
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            extra_ignore.insert(s.to_string());
                        }
                    }
                }
            }
        }
    }
    let extra_ignore: Vec<String> = extra_ignore.into_iter().collect();

    let owners_of = |file: &str| -> Vec<String> {
        let mut best_len = 0usize;
        let mut ids = BTreeSet::new();
        for rec in &records {
            if !rec.active() {
                continue;
            }
            for claim in &rec.claims {
                if claim.kind != "paths" || !claim.repo.eq_ignore_ascii_case(&repo) {
                    continue;
                }
                if matches_prefix(&claim.path, file) {
                    let plen = claim.path.len();
                    if plen > best_len {
                        best_len = plen;
                        ids.clear();
                        ids.insert(rec.id.clone());
                    } else if plen == best_len {
                        ids.insert(rec.id.clone());
                    }
                }
            }
        }
        ids.into_iter().collect()
    };

    let mut edits_by_id: BTreeMap<String, EditSpec> = BTreeMap::new();
    let mut planned_removals: Vec<JsonValue> = Vec::new();
    let mut planned_renames: Vec<JsonValue> = Vec::new();
    let mut renamed_out_of_prefix: Vec<JsonValue> = Vec::new();
    let mut emptied_folders_seen: BTreeSet<(String, String)> = BTreeSet::new();
    let mut emptied_folders: Vec<JsonValue> = Vec::new();
    let mut touched_features: BTreeSet<String> = BTreeSet::new();
    let mut unclaimed_source: BTreeSet<String> = BTreeSet::new();

    for entry in &entries {
        match entry {
            DiffEntry::Renamed { old, new } => {
                if !ignored(&repo, old, &extra_ignore) {
                    for id in owners_of(old) {
                        touched_features.insert(id);
                    }
                }
                if !ignored(&repo, new, &extra_ignore) {
                    for id in owners_of(new) {
                        touched_features.insert(id);
                    }
                }
                for rec in &records {
                    if !rec.active() {
                        continue;
                    }
                    let mut exact_hit = false;
                    for claim in &rec.claims {
                        if !claim.repo.eq_ignore_ascii_case(&repo) {
                            continue;
                        }
                        if claim.path == *old {
                            exact_hit = true;
                            let spec = edits_by_id.entry(rec.id.clone()).or_default();
                            match claim.kind {
                                "paths" => {
                                    spec.remove_paths.push((repo.clone(), old.clone()));
                                    spec.add_paths.push((repo.clone(), new.clone()));
                                }
                                "shared_paths" => {
                                    spec.remove_shared_paths.push((repo.clone(), old.clone()));
                                    spec.add_shared_paths.push((repo.clone(), new.clone()));
                                }
                                _ => {}
                            }
                            spec.replace_files
                                .push((format!("{repo}:{old}"), format!("{repo}:{new}")));
                            planned_renames.push(json!({
                                "feature": rec.id,
                                "kind": claim.kind,
                                "old": old,
                                "new": new,
                                "record": rec.record,
                            }));
                        } else if claim.kind == "paths"
                            && claim.path.ends_with('/')
                            && matches_prefix(&claim.path, old)
                            && !matches_prefix(&claim.path, new)
                        {
                            renamed_out_of_prefix.push(json!({
                                "feature": rec.id,
                                "prefix": claim.path,
                                "old": old,
                                "new": new,
                                "record": rec.record,
                            }));
                            if !folder_has_files(
                                &opts.repo_dir,
                                &opts.head,
                                opts.staged,
                                &claim.path,
                            ) && emptied_folders_seen
                                .insert((rec.id.clone(), claim.path.clone()))
                            {
                                emptied_folders.push(json!({
                                    "feature": rec.id,
                                    "prefix": claim.path,
                                    "record": rec.record,
                                }));
                            }
                        }
                    }
                    if exact_hit {
                        let spec = edits_by_id.entry(rec.id.clone()).or_default();
                        spec.notes.push(format!(
                            "Sync-diff {today}: moved `{repo}:{old}` -> `{repo}:{new}` ({ref_label})."
                        ));
                    }
                }
            }
            DiffEntry::Deleted(old) => {
                if !ignored(&repo, old, &extra_ignore) {
                    for id in owners_of(old) {
                        touched_features.insert(id);
                    }
                }
                for rec in &records {
                    if !rec.active() {
                        continue;
                    }
                    let mut exact_hit = false;
                    for claim in &rec.claims {
                        if !claim.repo.eq_ignore_ascii_case(&repo) {
                            continue;
                        }
                        if claim.path == *old {
                            exact_hit = true;
                            let spec = edits_by_id.entry(rec.id.clone()).or_default();
                            match claim.kind {
                                "paths" => spec.remove_paths.push((repo.clone(), old.clone())),
                                "shared_paths" => {
                                    spec.remove_shared_paths.push((repo.clone(), old.clone()))
                                }
                                _ => {}
                            }
                            spec.remove_files.push(format!("{repo}:{old}"));
                            planned_removals.push(json!({
                                "feature": rec.id,
                                "kind": claim.kind,
                                "path": old,
                                "record": rec.record,
                            }));
                        } else if claim.kind == "paths"
                            && claim.path.ends_with('/')
                            && matches_prefix(&claim.path, old)
                            && !folder_has_files(
                                &opts.repo_dir,
                                &opts.head,
                                opts.staged,
                                &claim.path,
                            )
                            && emptied_folders_seen.insert((rec.id.clone(), claim.path.clone()))
                        {
                            emptied_folders.push(json!({
                                "feature": rec.id,
                                "prefix": claim.path,
                                "record": rec.record,
                            }));
                        }
                    }
                    if exact_hit {
                        let spec = edits_by_id.entry(rec.id.clone()).or_default();
                        spec.notes.push(format!(
                            "Sync-diff {today}: removed deleted `{repo}:{old}` ({ref_label})."
                        ));
                    }
                }
            }
            DiffEntry::Added(new) => {
                let owners = owners_of(new);
                if owners.is_empty() {
                    if !ignored(&repo, new, &extra_ignore) {
                        unclaimed_source.insert(format!("{repo}:{new}"));
                    }
                } else if !ignored(&repo, new, &extra_ignore) {
                    for id in owners {
                        touched_features.insert(id);
                    }
                }
            }
            DiffEntry::Modified(p) => {
                if !ignored(&repo, p, &extra_ignore) {
                    for id in owners_of(p) {
                        touched_features.insert(id);
                    }
                }
            }
        }
    }

    if opts.stamp_verified && !short_sha.is_empty() {
        for id in &touched_features {
            let spec = edits_by_id.entry(id.clone()).or_default();
            spec.verified_at = Some(today.clone());
            spec.verified_commit = Some(format!("{repo}@{short_sha}"));
        }
    } else if !short_sha.is_empty() {
        for spec in edits_by_id.values_mut() {
            spec.verified_at = Some(today.clone());
            spec.verified_commit = Some(format!("{repo}@{short_sha}"));
        }
    }

    let rec_by_id: BTreeMap<&str, _> = records.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut updated_records: Vec<JsonValue> = Vec::new();
    let mut errors: Vec<JsonValue> = Vec::new();

    for (fid, spec) in &edits_by_id {
        let Some(rec) = rec_by_id.get(fid.as_str()) else {
            continue;
        };
        let Ok((_, text)) = load_record(&rec.record_abs) else {
            errors.push(json!({"feature": fid, "error": "unreadable_record"}));
            continue;
        };
        match apply_edits(&text, spec, ws.default_repo.as_deref()) {
            Ok((new_text, changes)) if !changes.is_empty() => {
                if opts.apply {
                    if let Err(e) = atomic_write(&rec.record_abs, new_text.as_bytes()) {
                        errors.push(json!({"feature": fid, "error": e.to_string()}));
                        continue;
                    }
                }
                updated_records.push(json!({
                    "feature": fid,
                    "record": rel_slash(&rec.record_abs, &ws.root),
                    "applied": opts.apply,
                    "changes": changes,
                }));
            }
            Ok(_) => {}
            Err(e) => errors.push(json!({"feature": fid, "error": e.to_string()})),
        }
    }

    let mut reindexed = false;
    if opts.apply && opts.reindex && !updated_records.is_empty() {
        reindexed = rebuild_index_if_changed(ws)?;
    }

    Ok(json!({
        "workspace": ws.title,
        "repo": repo,
        "range": range,
        "head_sha": short_sha,
        "apply": opts.apply,
        "reindexed": reindexed,
        "files_in_diff": entries.len(),
        "touched_features": touched_features.into_iter().collect::<Vec<_>>(),
        "planned_renames": planned_renames,
        "planned_removals": planned_removals,
        "renamed_out_of_prefix": renamed_out_of_prefix,
        "emptied_folders": emptied_folders,
        "unclaimed_source": unclaimed_source.into_iter().collect::<Vec<_>>(),
        "updated_records": updated_records,
        "errors": errors,
    }))
}

pub fn run(args: SyncDiffArgs) -> Result<i32> {
    let ws = args.workspace.resolve()?;
    let repo_dir = match args.repo_dir {
        Some(p) => normalize_path(&p),
        None => ws.root.clone(),
    };
    let opts = SyncDiffOpts {
        repo_dir,
        repo: args.repo,
        base: args.base,
        head: args.head,
        staged: args.staged,
        note_ref: args.note_ref,
        stamp_verified: args.stamp_verified,
        apply: args.apply,
        reindex: args.reindex,
    };
    let report = execute_sync_diff(&ws, &opts)?;

    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        let mode = if args.apply { "applied" } else { "dry-run" };
        println!(
            "sync-diff ({} {}, {mode}): files={} touched={} updated={} emptied={} unclaimed={}{}",
            report["repo"].as_str().unwrap_or(""),
            report["range"].as_str().unwrap_or(""),
            report["files_in_diff"],
            report["touched_features"].as_array().map_or(0, Vec::len),
            report["updated_records"].as_array().map_or(0, Vec::len),
            report["emptied_folders"].as_array().map_or(0, Vec::len),
            report["unclaimed_source"].as_array().map_or(0, Vec::len),
            if report["reindexed"] == JsonValue::Bool(true) {
                " [reindexed]"
            } else {
                ""
            },
        );
    }
    Ok(
        if report["errors"].as_array().is_some_and(|a| !a.is_empty()) {
            1
        } else {
            0
        },
    )
}
