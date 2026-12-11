//! All 7 inline feature-map hooks executed completely in-process (zero binary
//! spawning; calls validate, index, sync-diff, sync-checks, and audit directly).

use crate::commands::audit::{execute_audit, AuditOpts};
use crate::commands::sync_checks::{execute_sync_checks, SyncChecksOpts};
use crate::commands::sync_diff::{execute_sync_diff, SyncDiffOpts};
use crate::commands::validate::validate_workspace;
use crate::commands::which::strip_leading_dot_slash;
use crate::hook::card::{self, Features};
use crate::hook::hosts::{EventKind, HookEvent};
use crate::hook::shell::{
    commit_dirs, gh_run_url_from_event, pr_create_dirs, pr_merge_targets, push_to_main_dirs,
};
use crate::hook::state::{load_shown, load_touched, save_shown, save_touched, session_dir};
use crate::index::load_or_build_index;
use crate::workspace::Workspace;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const MAX_CARDS: usize = 2;
const NOTE_MARKER: &str = "__feature-map-note";

#[derive(Debug, Default)]
pub struct HookOutcome {
    pub context: String,
    pub block_reason: Option<String>,
}

fn is_edit_tool(tool: &str) -> bool {
    matches!(tool, "Edit" | "Write" | "MultiEdit" | "NotebookEdit")
}

fn is_file_tool(tool: &str) -> bool {
    matches!(
        tool,
        "Read" | "Edit" | "Write" | "MultiEdit" | "NotebookEdit"
    )
}

fn short_hash(parts: &[&str]) -> String {
    let mut d = Sha256::new();
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            d.update([0]);
        }
        d.update(p.as_bytes());
    }
    format!("{:x}", d.finalize())[..16].to_string()
}

fn auto_sync_enabled() -> bool {
    std::env::var("FEATURE_MAP_AUTO_SYNC").ok().as_deref() != Some("0")
}

fn summarize_sync_diff(
    doc: &Value,
    label: &str,
    already_record_edited: &BTreeSet<String>,
) -> Option<String> {
    let records_arr = doc.get("updated_records").and_then(Value::as_array);
    let updated: Vec<String> = records_arr
        .map(|a| {
            a.iter()
                .filter(|v| v.get("applied").and_then(Value::as_bool) == Some(true))
                .filter_map(|v| v.get("feature").and_then(Value::as_str))
                .map(str::to_owned)
                .take(6)
                .collect()
        })
        .unwrap_or_default();
    let planned_features: Vec<String> = records_arr
        .map(|a| {
            a.iter()
                .filter(|v| v.get("applied").and_then(Value::as_bool) == Some(false))
                .filter_map(|v| v.get("feature").and_then(Value::as_str))
                .map(str::to_owned)
                .take(6)
                .collect()
        })
        .unwrap_or_default();
    let deleted_pending: Vec<String> = doc
        .get("planned_removals")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| {
                    Some(format!(
                        "{}: {}",
                        v.get("feature")?.as_str()?,
                        v.get("path")?.as_str()?
                    ))
                })
                .take(4)
                .collect()
        })
        .unwrap_or_default();
    let emptied: Vec<String> = doc
        .get("emptied_folders")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| {
                    Some(format!(
                        "{}: {}",
                        v.get("feature")?.as_str()?,
                        v.get("prefix")?.as_str()?
                    ))
                })
                .take(4)
                .collect()
        })
        .unwrap_or_default();
    let unclaimed: Vec<String> = doc
        .get("unclaimed_source")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .take(5)
                .collect()
        })
        .unwrap_or_default();
    let untouched: Vec<String> = doc
        .get("touched_features")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .filter(|id| {
                    !already_record_edited.contains(*id) && !updated.iter().any(|u| u == id)
                })
                .map(str::to_owned)
                .take(6)
                .collect()
        })
        .unwrap_or_default();

    let mut lines = Vec::new();
    if !updated.is_empty() {
        let reindexed = doc
            .get("reindexed")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        lines.push(format!(
            "Feature map synced on {label}: updated {} record(s): {}{}",
            updated.len(),
            updated.join(", "),
            if reindexed { " (index rebuilt)" } else { "" }
        ));
    } else if !deleted_pending.is_empty() {
        lines.push(format!(
            "Feature map deleted-but-claimed on {label} (dry-run): {}",
            deleted_pending.join("; ")
        ));
    } else if !planned_features.is_empty() {
        lines.push(format!(
            "Feature map pending updates on {label} (dry-run): {}",
            planned_features.join(", ")
        ));
    }
    if !emptied.is_empty() {
        lines.push(format!(
            "Claimed folder(s) now empty: {}",
            emptied.join("; ")
        ));
    }
    if !unclaimed.is_empty() {
        lines.push(format!(
            "Unclaimed new source file(s): {} (claim with `feature-map annotate <id> --add-path <path> --reindex`)",
            unclaimed.join(", ")
        ));
    }
    if !untouched.is_empty() {
        lines.push(format!(
            "Diff ({label}) touched mapped feature(s) without a record edit this session: {}",
            untouched.join(", ")
        ));
    }
    if lines.is_empty() {
        None
    } else {
        Some(format!("{}\n", lines.join("\n")))
    }
}

pub fn evaluate(ws: &Workspace, event: &HookEvent, strict_pr_merge: bool) -> HookOutcome {
    let mut outcome = HookOutcome::default();
    if std::env::var("FEATURE_MAP_HOOKS").ok().as_deref() == Some("0") {
        return outcome;
    }
    let Some(ev_kind) = event.event else {
        return outcome;
    };
    let ws_hash = ws.workspace_hash();
    let Some(sdir) = session_dir(&ws_hash, &event.session_id) else {
        return outcome;
    };
    let mut shown = load_shown(&sdir);
    let shown_before = shown.clone();
    let mut chunks: Vec<String> = Vec::new();

    let load_features = || -> Option<Features> {
        let doc = load_or_build_index(ws).ok()?;
        Features::parse(&doc)
    };

    match ev_kind {
        // Hook 1: UserPromptSubmit prompt-time card injection
        EventKind::UserPromptSubmit => {
            if std::env::var("FEATURE_MAP_PROMPT_CARDS").ok().as_deref() == Some("0") {
                return outcome;
            }
            if let Some(features) = load_features() {
                let mut count = 0;
                for feat in features.search_prompt(&event.prompt, MAX_CARDS) {
                    let marker = format!("__feature-card:{}", feat.id);
                    if count >= MAX_CARDS || shown.contains(&marker) {
                        continue;
                    }
                    if let Some(txt) = card::card(&feat, &[]) {
                        chunks.push(txt);
                        shown.insert(marker);
                        count += 1;
                    }
                }
            }
        }

        // SessionStart: silent unless future opt-in
        EventKind::SessionStart => {}

        // Stop: opt-in stale-record reminder (`FEATURE_MAP_STOP_REMINDER=1`)
        EventKind::Stop => {
            if std::env::var("FEATURE_MAP_STOP_REMINDER").ok().as_deref() == Some("1") {
                let mut touched = load_touched(&sdir, &event.session_id);
                if touched.stop_warning_pending {
                    touched.stop_warning_pending = false;
                    let missing = touched.unrecorded();
                    if missing.is_empty() {
                        touched.last_stop_warned_ids.clear();
                        let _ = save_touched(&sdir, &touched);
                    } else {
                        let mut sorted_ids: Vec<String> =
                            missing.iter().map(|e| e.id.clone()).collect();
                        sorted_ids.sort();
                        sorted_ids.dedup();
                        if sorted_ids != touched.last_stop_warned_ids {
                            touched.last_stop_warned_ids = sorted_ids;
                            if save_touched(&sdir, &touched).is_ok() {
                                let missing_now = touched.unrecorded();
                                chunks.push(format!(
                                    "<feature-map>\n{}</feature-map>\n",
                                    card::warning("this session", &missing_now)
                                ));
                            }
                        } else {
                            let _ = save_touched(&sdir, &touched);
                        }
                    }
                }
            }
        }

        // PreToolUse: Hook 2 (pre-edit/read cards), Hook 4 (git commit), Hook 5 (gh pr create / git push main), Hook 6 (gh pr merge)
        EventKind::PreToolUse => {
            if is_file_tool(&event.tool) && !event.paths.is_empty() {
                if let Some(features) = load_features() {
                    let mut count = 0;
                    for raw_path in &event.paths {
                        if count >= MAX_CARDS {
                            break;
                        }
                        let Some((repo, rel)) = ws.resolve_file_to_repo(Path::new(raw_path)) else {
                            continue;
                        };
                        let clean_rel = strip_leading_dot_slash(&rel);
                        let Some((_, ids)) = features.owners(&repo, clean_rel) else {
                            continue;
                        };
                        let also = features.also_used_by(&repo, clean_rel, ids);
                        for id in ids {
                            if count >= MAX_CARDS {
                                break;
                            }
                            let marker = format!("__feature-card:{id}");
                            if shown.contains(&marker) {
                                continue;
                            }
                            if let Some(feat) = features.feature(id) {
                                if let Some(txt) = card::card(feat, &also) {
                                    chunks.push(txt);
                                    shown.insert(marker);
                                    count += 1;
                                }
                            }
                        }
                    }
                }
            }

            if event.tool == "Bash" && !event.command.is_empty() {
                let cwd = if event.cwd.is_empty() {
                    ws.root.to_string_lossy().into_owned()
                } else {
                    event.cwd.clone()
                };
                let touched = load_touched(&sdir, &event.session_id);
                let record_edited_ids = touched.record_edited_ids();

                // Hook 4: git commit -> staged sync-diff in-process
                for cdir in commit_dirs(&event.command, &cwd).into_iter().take(2) {
                    let marker = format!(
                        "__feature-map-commit:{}",
                        short_hash(&[&cdir, &event.command])
                    );
                    if shown.contains(&marker) {
                        continue;
                    }
                    let opts = SyncDiffOpts {
                        repo_dir: PathBuf::from(&cdir),
                        repo: None,
                        base: None,
                        head: "HEAD".to_string(),
                        staged: true,
                        note_ref: None,
                        stamp_verified: false,
                        apply: auto_sync_enabled(),
                        reindex: true,
                    };
                    if let Ok(doc) = execute_sync_diff(ws, &opts) {
                        if let Some(body) = summarize_sync_diff(&doc, "commit", &record_edited_ids)
                        {
                            chunks.push(format!("<feature-map>\n{body}</feature-map>\n"));
                            shown.insert(marker);
                        }
                    }
                }

                // Hook 5a: gh pr create -> branch sync-diff + stale reminder
                for pdir in pr_create_dirs(&event.command, &cwd).into_iter().take(2) {
                    let marker = format!(
                        "__feature-map-pr-create:{}",
                        short_hash(&[&pdir, &event.command])
                    );
                    if shown.contains(&marker) {
                        continue;
                    }
                    let opts = SyncDiffOpts {
                        repo_dir: PathBuf::from(&pdir),
                        repo: None,
                        base: None,
                        head: "HEAD".to_string(),
                        staged: false,
                        note_ref: None,
                        stamp_verified: false,
                        apply: auto_sync_enabled(),
                        reindex: true,
                    };
                    if let Ok(doc) = execute_sync_diff(ws, &opts) {
                        if let Some(body) =
                            summarize_sync_diff(&doc, "pr-create", &record_edited_ids)
                        {
                            chunks.push(format!("<feature-map>\n{body}</feature-map>\n"));
                            shown.insert(marker);
                        }
                    }
                }

                // Hook 5b: git push to main/master -> stale reminder + branch sync-diff
                let pdirs = push_to_main_dirs(&event.command, &cwd);
                if !pdirs.is_empty() {
                    let missing = touched.unrecorded();
                    if !missing.is_empty() {
                        let ids_joined = missing
                            .iter()
                            .map(|e| e.id.as_str())
                            .collect::<Vec<_>>()
                            .join(",");
                        let marker = format!(
                            "__feature-map-push:{}",
                            short_hash(&[&event.command, &ids_joined])
                        );
                        if !shown.contains(&marker) {
                            chunks.push(format!(
                                "<feature-map>\n{}</feature-map>\n",
                                card::warning("before this push, this session", &missing)
                            ));
                            shown.insert(marker);
                        }
                    }
                    for pdir in pdirs.into_iter().take(2) {
                        let marker = format!(
                            "__feature-map-push-diff:{}",
                            short_hash(&[&pdir, &event.command])
                        );
                        if shown.contains(&marker) {
                            continue;
                        }
                        let opts = SyncDiffOpts {
                            repo_dir: PathBuf::from(&pdir),
                            repo: None,
                            base: None,
                            head: "HEAD".to_string(),
                            staged: false,
                            note_ref: None,
                            stamp_verified: false,
                            apply: auto_sync_enabled(),
                            reindex: true,
                        };
                        if let Ok(doc) = execute_sync_diff(ws, &opts) {
                            if let Some(body) =
                                summarize_sync_diff(&doc, "push", &record_edited_ids)
                            {
                                chunks.push(format!("<feature-map>\n{body}</feature-map>\n"));
                                shown.insert(marker);
                            }
                        }
                    }
                }

                // Hook 6: gh pr merge -> in-process PR audit (advisory by default; blocks ONLY if strict_pr_merge)
                let (slugs, _) = ws.github_slugs(None);
                let default_slug = ws
                    .default_repo
                    .as_deref()
                    .and_then(|r| slugs.get(r).map(String::as_str));
                let merge_targets = pr_merge_targets(&event.command, &cwd, default_slug);
                if !merge_targets.is_empty() {
                    let pr_specs: Vec<String> = merge_targets
                        .iter()
                        .take(4)
                        .map(|(slug, n)| format!("{slug}#{n}"))
                        .collect();
                    let opts = AuditOpts {
                        paths: false,
                        prs: pr_specs.clone(),
                        since: None,
                        max_prs: 4,
                        remote: false,
                        fetch: false,
                        org: None,
                        gh_timeout: 3,
                    };
                    if let Ok((doc, true)) = execute_audit(ws, &opts) {
                        let mut findings = Vec::new();
                        if let Some(prs) = doc.get("prs").and_then(Value::as_array) {
                            for pr in prs {
                                if let Some(deleted) =
                                    pr.get("deleted_but_claimed").and_then(Value::as_array)
                                {
                                    for item in deleted {
                                        if findings.len() >= 6 {
                                            break;
                                        }
                                        let feat = item
                                            .get("feature")
                                            .and_then(Value::as_str)
                                            .unwrap_or("unknown");
                                        let path =
                                            item.get("path").and_then(Value::as_str).unwrap_or("");
                                        let rec = item
                                            .get("record")
                                            .and_then(Value::as_str)
                                            .unwrap_or("");
                                        findings.push(format!("  - {feat}: {path} ({rec})"));
                                    }
                                }
                            }
                        }
                        if !findings.is_empty() {
                            let msg = format!(
                                "Feature map audit found deleted-but-claimed paths in {}:\n{}\nFix: update each listed record and run `feature-map validate --reindex`.",
                                pr_specs.join(", "),
                                findings.join("\n")
                            );
                            if strict_pr_merge {
                                outcome.block_reason = Some(msg);
                            } else {
                                chunks.push(format!("<feature-map>\n{msg}\n</feature-map>\n"));
                            }
                        }
                    }
                }
            }
        }

        // PostToolUse: Hook 2 (read/edit cards + tracking + unclaimed note), Hook 3 (record validate+reindex), Hook 7 (gh run view/watch -> sync-checks)
        EventKind::PostToolUse => {
            // Hook 7: PostToolUse Bash `gh run view`/`watch` -> auto-record real `last_check` in-process.
            // Runs even if `gh run watch --exit-status` exited non-zero so failures record too.
            if event.tool == "Bash" && !event.command.is_empty() {
                if let Some(run_url) = gh_run_url_from_event(&event.command, &event.response_text) {
                    let run_id = run_url.rsplit('/').next().unwrap_or("run");
                    let marker = format!("__feature-map-check-sync:{run_id}");
                    if !shown.contains(&marker) {
                        let opts = SyncChecksOpts {
                            branch: "main".to_string(),
                            org: None,
                            run_url: Some(run_url.clone()),
                            repo: None,
                            feature: None,
                            by: None,
                            gh_timeout: 5,
                            reindex: true,
                            dry_run: false,
                        };
                        if let Ok(summary) = execute_sync_checks(ws, &opts) {
                            let recorded_count = summary["recorded_count"].as_u64().unwrap_or(0);
                            if recorded_count > 0 {
                                let names: Vec<String> = summary["recorded"]
                                    .as_array()
                                    .map(|arr| {
                                        arr.iter()
                                            .filter_map(|r| {
                                                Some(format!(
                                                    "{} ({})",
                                                    r["feature"].as_str()?,
                                                    r["result"].as_str()?
                                                ))
                                            })
                                            .take(6)
                                            .collect()
                                    })
                                    .unwrap_or_default();
                                chunks.push(format!(
                                    "<feature-map>\nRecorded check result from {run_url}: {}\n</feature-map>\n",
                                    names.join(", ")
                                ));
                                shown.insert(marker);
                            }
                        }
                    }
                }
            }

            if event.tool_failed || !is_file_tool(&event.tool) || event.paths.is_empty() {
                // Nothing further for failed or non-file tool calls
            } else {
                let edit = is_edit_tool(&event.tool);

                // Hook 3: PostToolUse Write/Edit on a feature record -> validate + auto-reindex in-process
                if edit {
                    let mut touched = load_touched(&sdir, &event.session_id);
                    let touched_before = touched.clone();
                    for raw_path in &event.paths {
                        let p = Path::new(raw_path);
                        if let Some(fid) = ws.feature_id_from_record_path(p) {
                            let rel = crate::workspace::rel_slash(p, &ws.root);
                            touched.record_edited(&fid, &rel);
                            if let Ok(val_out) = validate_workspace(ws, None, Some(p), true) {
                                if !val_out.ok {
                                    chunks.push(format!(
                                        "<feature-map>\nFeature record `{fid}` failed validation:\n- {}\n</feature-map>\n",
                                        val_out.errors.join("\n- ")
                                    ));
                                } else if val_out.reindexed {
                                    chunks.push(format!(
                                        "<feature-map>\nValidated `{fid}` and rebuilt feature-map index.\n</feature-map>\n"
                                    ));
                                }
                            }
                        }
                    }
                    if touched != touched_before {
                        let _ = save_touched(&sdir, &touched);
                    }
                }

                // Hook 2: Read/Edit feature card injection + behavioral edit tracking + unclaimed new-code note
                if let Some(features) = load_features() {
                    let mut touched = load_touched(&sdir, &event.session_id);
                    let touched_before = touched.clone();
                    let mut cards = 0;

                    for raw_path in &event.paths {
                        let Some((repo, rel)) = ws.resolve_file_to_repo(Path::new(raw_path)) else {
                            continue;
                        };
                        let clean_rel = strip_leading_dot_slash(&rel);
                        let is_behavioral = !features.ignored(&repo, clean_rel);

                        match features.owners(&repo, clean_rel) {
                            Some((_, ids)) => {
                                let also = features.also_used_by(&repo, clean_rel, ids);
                                for id in ids {
                                    if let Some(feat) = features.feature(id) {
                                        if edit && is_behavioral {
                                            touched.code_edited(&feat.id, &feat.record);
                                        }
                                        let marker = format!("__feature-card:{}", feat.id);
                                        if cards < MAX_CARDS && !shown.contains(&marker) {
                                            if let Some(txt) = card::card(feat, &also) {
                                                chunks.push(txt);
                                                shown.insert(marker);
                                                cards += 1;
                                            }
                                        }
                                    }
                                }
                            }
                            None => {
                                if edit
                                    && event.tool == "Write"
                                    && event.file_created
                                    && is_behavioral
                                    && features.maps(&repo)
                                    && !shown.contains(NOTE_MARKER)
                                {
                                    chunks.push(format!(
                                        "<feature-map>\n{}</feature-map>\n",
                                        card::unmapped_note(
                                            &repo,
                                            clean_rel,
                                            &features.records_dir()
                                        )
                                    ));
                                    shown.insert(NOTE_MARKER.to_string());
                                }
                            }
                        }
                    }

                    if touched != touched_before {
                        let _ = save_touched(&sdir, &touched);
                    }
                }
            }
        }
    }

    if shown != shown_before {
        let _ = save_shown(&sdir, &shown);
    }

    outcome.context = chunks.join("");
    outcome
}
