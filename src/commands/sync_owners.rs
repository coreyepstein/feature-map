//! `feature-map sync-owners`: propose or backfill verified feature owners from
//! local git commit history, optional `--authors-map`, `feature-map.yaml`
//! `authors:`, and optional `CODEOWNERS`.
//!
//! Invariants:
//! - Dry-run by default; requires `--apply` to edit files.
//! - Only touches non-retired records whose current `owner` is `unknown` or empty.
//! - Requires `>= --min-commits` and `>= --min-share`, rejecting exact ties and bots.
//! - Writes atomically through `annotate::apply_edits` (frozen `id`/`checks`/`last_check`).

use crate::commands::annotate::{apply_edits, EditSpec};
use crate::index::rebuild_index_if_changed;
use crate::records::{atomic_write, extract_path_entries, get_str, load_record, record_paths};
use crate::workspace::{rel_slash, Workspace, WorkspaceArgs};
use anyhow::{bail, Result};
use clap::Args;
use serde_json::{json, Value as JsonValue};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Args)]
pub struct SyncOwnersArgs {
    /// Minimum matched non-merge commits for the top author to assign ownership
    #[arg(long, default_value_t = 2)]
    pub min_commits: usize,

    /// Minimum share (0.0..=1.0) of matched human commits held by the top author
    #[arg(long, default_value_t = 0.5)]
    pub min_share: f64,

    /// Maximum commits to inspect per repo per feature record
    #[arg(long, default_value_t = 60)]
    pub max_commits: usize,

    /// Optional JSON file mapping lowercase email or display name -> owner slug
    #[arg(long, value_name = "PATH")]
    pub authors_map: Option<PathBuf>,

    /// Maximum number of records to update (0 = unlimited)
    #[arg(long, default_value_t = 0)]
    pub limit: usize,

    /// Write verified owner updates to disk (omit for dry-run preview)
    #[arg(long)]
    pub apply: bool,

    /// Rebuild index.json when `--apply` modifies any record
    #[arg(long)]
    pub reindex: bool,

    /// Emit one JSON summary object
    #[arg(long)]
    pub json: bool,

    #[command(flatten)]
    pub workspace: WorkspaceArgs,
}

fn load_explicit_authors(ws: &Workspace, authors_map: Option<&Path>) -> HashMap<String, String> {
    let mut map: HashMap<String, String> = HashMap::new();
    for (k, v) in &ws.authors {
        map.insert(k.to_ascii_lowercase(), v.to_ascii_lowercase());
    }
    if let Some(p) = authors_map {
        if let Ok(raw) = fs::read_to_string(p) {
            if let Ok(JsonValue::Object(obj)) = serde_json::from_str::<JsonValue>(&raw) {
                for (k, v) in obj {
                    if let Some(val) = v.as_str() {
                        let ck = k.trim().to_ascii_lowercase();
                        let cv = val.trim().to_ascii_lowercase();
                        if !ck.is_empty() && !cv.is_empty() {
                            map.insert(ck, cv);
                        }
                    }
                }
            }
        }
    }
    map
}

fn sanitize_slug(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .trim()
        .trim_start_matches('@')
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches(|c| matches!(c, '-' | '.' | '_'));
    if trimmed.is_empty() || trimmed.len() > 64 {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn infer_slug_from_git_author(email: &str, name: &str) -> Option<String> {
    if let Some(local) = email.strip_suffix("@users.noreply.github.com") {
        let login = local.rsplit('+').next().unwrap_or(local);
        if let Some(s) = sanitize_slug(login) {
            return Some(s);
        }
    }
    if let Some((local, _)) = email.split_once('@') {
        if let Some(s) = sanitize_slug(local) {
            return Some(s);
        }
    }
    sanitize_slug(name)
}

fn is_bot_author(email: &str, name: &str) -> bool {
    let e = email.to_ascii_lowercase();
    let n = name.to_ascii_lowercase();
    e.contains("[bot]")
        || e.contains("bot@")
        || e.contains("noreply@anthropic.com")
        || n.contains("[bot]")
        || n == "github actions"
        || n == "dependabot"
        || n == "renovate"
        || n == "claude"
}

fn load_codeowners(checkout: &Path) -> Vec<(String, String)> {
    let mut rules = Vec::new();
    for rel in [".github/CODEOWNERS", "CODEOWNERS", "docs/CODEOWNERS"] {
        let p = checkout.join(rel);
        let Ok(raw) = fs::read_to_string(p) else {
            continue;
        };
        for line in raw.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            let mut parts = t.split_whitespace();
            let Some(pattern) = parts.next() else {
                continue;
            };
            let Some(first_owner) = parts.next() else {
                continue;
            };
            let owner_clean = first_owner
                .rsplit('/')
                .next()
                .unwrap_or(first_owner)
                .trim_start_matches('@');
            if let Some(slug) = sanitize_slug(owner_clean) {
                rules.push((pattern.trim_start_matches('/').to_string(), slug));
            }
        }
        break;
    }
    rules
}

fn codeowner_for_paths(rules: &[(String, String)], paths: &[String]) -> Option<String> {
    let mut matched: Option<String> = None;
    for (pattern, owner) in rules {
        let norm_pat = pattern.trim_end_matches('*');
        if norm_pat.is_empty() || norm_pat == "/" {
            matched = Some(owner.clone());
            continue;
        }
        if paths.iter().any(|p| {
            let cp = p.trim_start_matches('/');
            cp.starts_with(norm_pat) || norm_pat.starts_with(cp)
        }) {
            matched = Some(owner.clone());
        }
    }
    matched
}

fn pick_owner(
    counts: &BTreeMap<String, usize>,
    min_commits: usize,
    min_share: f64,
) -> Option<(String, usize, usize, f64)> {
    let total: usize = counts.values().sum();
    if total == 0 {
        return None;
    }
    let mut ranked: Vec<(&String, &usize)> = counts.iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    let (top_slug, &top_count) = ranked[0];
    if ranked.len() >= 2 && *ranked[1].1 == top_count {
        return None;
    }
    let share = (top_count as f64) / (total as f64);
    if top_count >= min_commits && share >= min_share {
        Some((top_slug.clone(), top_count, total, share))
    } else {
        None
    }
}

pub fn run(args: SyncOwnersArgs) -> Result<i32> {
    if !(0.0..=1.0).contains(&args.min_share) || args.min_share == 0.0 {
        bail!("--min-share must be in (0.0, 1.0]");
    }
    let ws = args.workspace.resolve()?;
    if !ws.features_dir.is_dir() {
        bail!("missing features dir: {}", ws.features_dir.display());
    }

    let explicit_map = load_explicit_authors(&ws, args.authors_map.as_deref());
    let has_explicit_map = !explicit_map.is_empty();
    let mut codeowners_cache: HashMap<String, Vec<(String, String)>> = HashMap::new();

    let mut scanned = 0usize;
    let mut already_owned = 0usize;
    let mut no_local_repo = 0usize;
    let mut insufficient_signal = 0usize;
    let mut updates: Vec<JsonValue> = Vec::new();
    let mut errors: Vec<JsonValue> = Vec::new();
    let mut any_written = false;
    let max_str = args.max_commits.max(1).to_string();

    for path in record_paths(&ws.features_dir) {
        let Ok((fm, text)) = load_record(&path) else {
            continue;
        };
        if get_str(&fm, "status") == Some("retired") {
            continue;
        }
        scanned += 1;
        let cur_owner = get_str(&fm, "owner").unwrap_or("").trim();
        if !cur_owner.is_empty() && !cur_owner.eq_ignore_ascii_case("unknown") {
            already_owned += 1;
            continue;
        }
        let fid = get_str(&fm, "id").unwrap_or("").to_string();
        if fid.is_empty() {
            continue;
        }

        let mut paths_by_repo: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (repo, prefix) in extract_path_entries(&fm, "paths", ws.default_repo.as_deref()) {
            let pt = prefix.trim().trim_start_matches("./").to_string();
            if !repo.is_empty() && !pt.is_empty() {
                paths_by_repo.entry(repo).or_default().push(pt);
            }
        }
        if paths_by_repo.is_empty() {
            insufficient_signal += 1;
            continue;
        }

        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut checked_any_repo = false;
        let mut codeowner_fallback: Option<String> = None;

        for (repo, rpaths) in &paths_by_repo {
            let Some(checkout) = ws.repo_checkout(repo) else {
                continue;
            };
            checked_any_repo = true;

            let co_rules = codeowners_cache
                .entry(repo.clone())
                .or_insert_with(|| load_codeowners(&checkout));
            if codeowner_fallback.is_none() {
                codeowner_fallback = codeowner_for_paths(co_rules, rpaths);
            }

            let mut cmd = Command::new("git");
            cmd.arg("-C")
                .arg(&checkout)
                .args([
                    "log",
                    "--no-merges",
                    "-n",
                    &max_str,
                    "--format=%ae\t%an",
                    "--",
                ])
                .args(rpaths.iter().take(20))
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            let Ok(out) = cmd.output() else {
                continue;
            };
            if !out.status.success() {
                continue;
            }
            let stdout = String::from_utf8_lossy(&out.stdout);
            for line in stdout.lines() {
                let mut cols = line.splitn(2, '\t');
                let email = cols.next().unwrap_or("").trim().to_ascii_lowercase();
                let name = cols.next().unwrap_or("").trim().to_ascii_lowercase();
                if email.is_empty() || is_bot_author(&email, &name) {
                    continue;
                }
                let matched = if has_explicit_map {
                    explicit_map
                        .get(&email)
                        .or_else(|| explicit_map.get(&name))
                        .or_else(|| {
                            let hy = name.split_whitespace().collect::<Vec<_>>().join("-");
                            explicit_map.get(&hy)
                        })
                        .or_else(|| {
                            email
                                .strip_suffix("@users.noreply.github.com")
                                .and_then(|local| local.rsplit('+').next())
                                .and_then(|login| explicit_map.get(login))
                        })
                        .cloned()
                } else {
                    infer_slug_from_git_author(&email, &name)
                };
                if let Some(slug) = matched {
                    *counts.entry(slug).or_insert(0) += 1;
                }
            }
        }

        if !checked_any_repo {
            no_local_repo += 1;
            continue;
        }

        let chosen = if let Some((owner_slug, top_commits, total_matched, share)) =
            pick_owner(&counts, args.min_commits, args.min_share)
        {
            Some((owner_slug, "git-log", top_commits, total_matched, share))
        } else {
            codeowner_fallback.map(|co| (co, "codeowners", 0, 0, 1.0))
        };

        let Some((owner_slug, source, top_commits, total_matched, share)) = chosen else {
            insufficient_signal += 1;
            continue;
        };

        if args.limit > 0 && updates.len() >= args.limit {
            break;
        }

        let mut applied = false;
        if args.apply {
            let spec = EditSpec {
                owner: Some(owner_slug.clone()),
                ..Default::default()
            };
            match apply_edits(&text, &spec, ws.default_repo.as_deref()) {
                Ok((new_text, changes)) if !changes.is_empty() => {
                    if let Err(e) = atomic_write(&path, new_text.as_bytes()) {
                        errors.push(json!({"feature": fid, "error": e.to_string()}));
                        continue;
                    }
                    applied = true;
                    any_written = true;
                }
                Ok(_) => {}
                Err(e) => {
                    errors.push(json!({"feature": fid, "error": e.to_string()}));
                    continue;
                }
            }
        }

        updates.push(json!({
            "feature": fid,
            "record": rel_slash(&path, &ws.root),
            "owner": owner_slug,
            "source": source,
            "commits": top_commits,
            "total_matched": total_matched,
            "share": (share * 1000.0).round() / 1000.0,
            "applied": applied,
        }));
    }

    let mut reindexed = false;
    if any_written && args.reindex {
        reindexed = rebuild_index_if_changed(&ws)?;
    }

    let mut by_owner: BTreeMap<String, usize> = BTreeMap::new();
    for u in &updates {
        if let Some(o) = u["owner"].as_str() {
            *by_owner.entry(o.to_string()).or_insert(0) += 1;
        }
    }

    let summary = json!({
        "workspace": ws.title,
        "apply": args.apply,
        "reindexed": reindexed,
        "scanned_active": scanned,
        "already_owned": already_owned,
        "proposed_or_updated": updates.len(),
        "no_local_repo": no_local_repo,
        "insufficient_signal": insufficient_signal,
        "by_owner": by_owner,
        "error_count": errors.len(),
        "updates": updates,
        "errors": errors,
    });

    if args.json {
        println!("{}", serde_json::to_string_pretty(&summary)?);
    } else {
        println!(
            "sync-owners ({}{}): scanned={} already_owned={} matched={} no_local_repo={} insufficient={} errors={}{}",
            ws.title,
            if args.apply { "" } else { " dry-run" },
            scanned,
            already_owned,
            updates.len(),
            no_local_repo,
            insufficient_signal,
            errors.len(),
            if reindexed { " [reindexed]" } else { "" },
        );
        for (o, n) in &by_owner {
            println!("  {o}: {n}");
        }
    }
    Ok(if errors.is_empty() { 0 } else { 1 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pick_owner_enforces_min_commits_share_and_no_ties() {
        let mut c = BTreeMap::new();
        c.insert("alice".into(), 3);
        c.insert("bob".into(), 1);
        let hit = pick_owner(&c, 2, 0.5).expect("clear winner");
        assert_eq!(hit.0, "alice");
        assert_eq!(hit.1, 3);

        let mut tie = BTreeMap::new();
        tie.insert("alice".into(), 3);
        tie.insert("bob".into(), 3);
        assert!(pick_owner(&tie, 2, 0.5).is_none());

        let mut low = BTreeMap::new();
        low.insert("alice".into(), 1);
        assert!(pick_owner(&low, 2, 0.5).is_none());
    }
}
