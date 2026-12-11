//! Atomic, secret-checked mechanical updates to a feature record (`paths`,
//! `shared_paths`, `files`, `projects`, `status`, `owner`, `verified_at`,
//! `verified_commit`, and `## Notes` entries).
//!
//! Invariants:
//! - Rejects secret-shaped strings before writing.
//! - Preserves YAML frontmatter layout and verifies round-trip parse with
//!   frozen `id`, `checks`, and `last_check` before atomic rename.
//! - Idempotent: repeating an edit leaves the file untouched.

use crate::index::rebuild_index_if_changed;
use crate::records::{
    atomic_write, body_after_frontmatter, find_block, find_record, get_str, has_secret_shape,
    load_record, split_frontmatter, ALLOWED_STATUS,
};
use crate::workspace::{normalize_path, rel_slash, Workspace, WorkspaceArgs};
use anyhow::{bail, Result};
use chrono::NaiveDate;
use clap::Args;
use regex::Regex;
use serde::Serialize;
use serde_yaml::Value;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Debug, Args)]
pub struct AnnotateArgs {
    /// Feature record id (e.g. auth.login)
    pub feature_id: String,

    /// Add an owned path prefix (`repo:prefix`, or `prefix` in single-repo mode)
    #[arg(long = "add-path", value_name = "PATH")]
    pub add_paths: Vec<String>,

    /// Remove an owned path prefix (`repo:prefix`, or `prefix` in single-repo mode)
    #[arg(long = "remove-path", value_name = "PATH")]
    pub remove_paths: Vec<String>,

    /// Add a shared path prefix (`repo:prefix`, or `prefix` in single-repo mode)
    #[arg(long = "add-shared-path", value_name = "PATH")]
    pub add_shared_paths: Vec<String>,

    /// Remove a shared path prefix (`repo:prefix`, or `prefix` in single-repo mode)
    #[arg(long = "remove-shared-path", value_name = "PATH")]
    pub remove_shared_paths: Vec<String>,

    /// Add a project slug to `projects:` (repeatable)
    #[arg(long = "add-project", value_name = "PROJECT_SLUG")]
    pub add_projects: Vec<String>,

    /// Update `status:` (idea, in-build, live, unverified, retired, internal)
    #[arg(long)]
    pub status: Option<String>,

    /// Update `owner:` (short lowercase slug, e.g. alice, bob, platform)
    #[arg(long)]
    pub owner: Option<String>,

    /// Update `verified_at:` (YYYY-MM-DD)
    #[arg(long)]
    pub verified_at: Option<String>,

    /// Update `verified_commit:` (e.g. web-app@abc1234)
    #[arg(long)]
    pub verified_commit: Option<String>,

    /// Append a line under `## Notes` (idempotent if already present; repeatable)
    #[arg(long = "note")]
    pub notes: Vec<String>,

    /// Rebuild index.json when the record changed
    #[arg(long)]
    pub reindex: bool,

    /// Preview changes without writing to disk
    #[arg(long)]
    pub dry_run: bool,

    /// Alternate features directory (for testing without touching real records)
    #[arg(long)]
    pub features_dir: Option<PathBuf>,

    /// Print one JSON object
    #[arg(long)]
    pub json: bool,

    #[command(flatten)]
    pub workspace: WorkspaceArgs,
}

#[derive(Debug, Default, Clone)]
pub struct EditSpec {
    pub add_paths: Vec<(String, String)>,
    pub remove_paths: Vec<(String, String)>,
    pub add_shared_paths: Vec<(String, String)>,
    pub remove_shared_paths: Vec<(String, String)>,
    pub replace_files: Vec<(String, String)>,
    pub remove_files: Vec<String>,
    pub add_projects: Vec<String>,
    pub status: Option<String>,
    pub owner: Option<String>,
    pub verified_at: Option<String>,
    pub verified_commit: Option<String>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnnotateOutput {
    pub feature_id: String,
    pub record: String,
    pub changed: bool,
    pub dry_run: bool,
    pub reindexed: bool,
    pub changes: Vec<String>,
}

fn repo_slug_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[a-z0-9][a-z0-9._-]*$").unwrap())
}

fn project_slug_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[a-z0-9][a-z0-9._-]{0,127}$").unwrap())
}

fn owner_slug_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[a-z0-9][a-z0-9._-]{0,63}$").unwrap())
}

pub fn parse_repo_prefix(raw: &str, default_repo: Option<&str>) -> Result<(String, String)> {
    let trimmed = raw.trim();
    if has_secret_shape(trimmed) {
        bail!("refused: path looks like a secret or credential");
    }
    let (repo_raw, prefix_raw) = match trimmed.split_once(':') {
        Some((r, p)) => (r.trim().to_ascii_lowercase(), p.trim()),
        None => match default_repo {
            Some(def) => (def.to_ascii_lowercase(), trimmed),
            None => bail!("refused: expected repo:prefix, got {:?}", raw),
        },
    };
    let mut prefix = prefix_raw;
    while let Some(rest) = prefix.strip_prefix("./") {
        prefix = rest;
    }
    let prefix = prefix.trim_start_matches('/');
    if !repo_slug_re().is_match(&repo_raw) {
        bail!("refused: invalid repo slug {:?}", repo_raw);
    }
    if prefix.is_empty()
        || prefix.contains('*')
        || prefix.contains('\n')
        || prefix.contains('\r')
        || prefix.chars().any(char::is_control)
    {
        bail!("refused: invalid path prefix {:?}", prefix);
    }
    Ok((repo_raw, prefix.to_string()))
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
    {
        let inner = &t[1..t.len() - 1];
        if t.starts_with('"') {
            return inner.replace("\\\"", "\"").replace("\\\\", "\\");
        }
        return inner.replace("''", "'");
    }
    t.to_string()
}

fn parse_repo_prefix_items(
    lines: &[String],
    start: usize,
    end: usize,
    default_repo: Option<&str>,
) -> Vec<(String, String)> {
    let mut items = Vec::new();
    let mut i = start + 1;
    while i < end {
        let t = lines[i].trim();
        if let Some(rest) = t.strip_prefix("- repo:") {
            let repo = unquote(rest).to_ascii_lowercase();
            let mut prefix = String::new();
            if i + 1 < end {
                if let Some(pr) = lines[i + 1].trim().strip_prefix("prefix:") {
                    prefix = unquote(pr);
                    i += 1;
                }
            }
            if !repo.is_empty() && !prefix.is_empty() {
                items.push((repo, prefix));
            }
        } else if let Some(rest) = t.strip_prefix("- prefix:") {
            let prefix = unquote(rest);
            let mut repo = String::new();
            if i + 1 < end {
                if let Some(rr) = lines[i + 1].trim().strip_prefix("repo:") {
                    repo = unquote(rr).to_ascii_lowercase();
                    i += 1;
                }
            }
            if repo.is_empty() {
                if let Some(def) = default_repo {
                    repo = def.to_ascii_lowercase();
                }
            }
            if !repo.is_empty() && !prefix.is_empty() {
                items.push((repo, prefix));
            }
        } else if let Some(rest) = t.strip_prefix("- ") {
            let val = unquote(rest);
            if !val.is_empty() {
                if let Some(def) = default_repo {
                    items.push((def.to_ascii_lowercase(), val));
                }
            }
        }
        i += 1;
    }
    items
}

fn render_repo_prefix_block(key: &str, items: &[(String, String)]) -> Result<Vec<String>> {
    if items.is_empty() {
        return Ok(vec![format!("{key}: []")]);
    }
    let mut out = vec![format!("{key}:")];
    for (repo, prefix) in items {
        out.push(format!("  - repo: {repo}"));
        out.push(format!("    prefix: {}", serde_json::to_string(prefix)?));
    }
    Ok(out)
}

fn parse_string_list(lines: &[String], start: usize, end: usize) -> Vec<String> {
    let header = lines[start]
        .split_once(':')
        .map(|(_, v)| v.trim())
        .unwrap_or("");
    if header.starts_with('[') && header.ends_with(']') {
        let inner = header[1..header.len() - 1].trim();
        if inner.is_empty() {
            return Vec::new();
        }
        return inner
            .split(',')
            .map(unquote)
            .filter(|s| !s.is_empty())
            .collect();
    }
    let mut out = Vec::new();
    for line in &lines[start + 1..end] {
        if let Some(rest) = line.trim().strip_prefix('-') {
            let v = unquote(rest);
            if !v.is_empty() {
                out.push(v);
            }
        }
    }
    out
}

fn render_string_list(key: &str, items: &[String]) -> Result<Vec<String>> {
    if items.is_empty() {
        return Ok(vec![format!("{key}: []")]);
    }
    let mut out = vec![format!("{key}:")];
    for item in items {
        out.push(format!("  - {}", serde_json::to_string(item)?));
    }
    Ok(out)
}

fn ensure_repo_listed(
    lines: &mut Vec<String>,
    repo: &str,
    changes: &mut Vec<String>,
) -> Result<()> {
    if let Some((s, e)) = find_block(lines, "repos") {
        let mut items = parse_string_list(lines, s, e);
        if !items.iter().any(|r| r.eq_ignore_ascii_case(repo)) {
            items.push(repo.to_string());
            let fresh = render_string_list("repos", &items)?;
            lines.splice(s..e, fresh);
            changes.push(format!("repos: added {repo}"));
        }
    }
    Ok(())
}

fn update_prefix_section(
    lines: &mut Vec<String>,
    key: &str,
    add: &[(String, String)],
    remove: &[(String, String)],
    insert_after: &str,
    default_repo: Option<&str>,
    changes: &mut Vec<String>,
) -> Result<()> {
    if add.is_empty() && remove.is_empty() {
        return Ok(());
    }
    let existing = find_block(lines, key);
    let mut items = match existing {
        Some((s, e)) => parse_repo_prefix_items(lines, s, e, default_repo),
        None => Vec::new(),
    };
    let mut section_changed = false;
    for (repo, prefix) in remove {
        let before = items.len();
        items.retain(|(r, p)| !(r.eq_ignore_ascii_case(repo) && p == prefix));
        if items.len() < before {
            section_changed = true;
            changes.push(format!("{key}: removed {repo}:{prefix}"));
        }
    }
    let mut added_repos = Vec::new();
    for (repo, prefix) in add {
        if !items
            .iter()
            .any(|(r, p)| r.eq_ignore_ascii_case(repo) && p == prefix)
        {
            items.push((repo.clone(), prefix.clone()));
            section_changed = true;
            added_repos.push(repo.clone());
            changes.push(format!("{key}: added {repo}:{prefix}"));
        }
    }
    if !section_changed {
        return Ok(());
    }
    let fresh = render_repo_prefix_block(key, &items)?;
    if let Some((s, e)) = existing {
        lines.splice(s..e, fresh);
    } else if let Some((_, e)) = find_block(lines, insert_after) {
        lines.splice(e..e, fresh);
    } else {
        lines.extend(fresh);
    }
    for repo in added_repos {
        ensure_repo_listed(lines, &repo, changes)?;
    }
    Ok(())
}

fn set_scalar(lines: &mut Vec<String>, key: &str, value: &str, insert_after: &[&str]) -> bool {
    let rendered = format!("{key}: {value}");
    if let Some((s, e)) = find_block(lines, key) {
        if e == s + 1 && lines[s].trim() == rendered.trim() {
            return false;
        }
        lines.splice(s..e, [rendered]);
        return true;
    }
    for anchor in insert_after {
        if let Some((_, e)) = find_block(lines, anchor) {
            lines.splice(e..e, [rendered]);
            return true;
        }
    }
    lines.push(rendered);
    true
}

fn append_notes(body: &str, notes: &[String], changes: &mut Vec<String>) -> String {
    let mut to_add = Vec::new();
    for note in notes {
        let clean = note.trim();
        if clean.is_empty() {
            continue;
        }
        if !body.contains(clean) {
            to_add.push(clean.to_string());
        }
    }
    if to_add.is_empty() {
        return body.to_string();
    }
    for n in &to_add {
        changes.push(format!("notes: appended {:?}", n));
    }
    let mut lines: Vec<String> = body.split('\n').map(|s| s.to_string()).collect();
    if let Some(notes_hdr) = lines.iter().position(|l| l.trim() == "## Notes") {
        let mut insert_at = lines.len();
        for (i, line) in lines.iter().enumerate().skip(notes_hdr + 1) {
            if line.starts_with("## ") {
                insert_at = i;
                break;
            }
        }
        while insert_at > notes_hdr + 1 && lines[insert_at - 1].trim().is_empty() {
            insert_at -= 1;
        }
        let mut block = Vec::new();
        block.push(String::new());
        for n in to_add {
            block.push(n);
        }
        if insert_at < lines.len() {
            block.push(String::new());
        }
        lines.splice(insert_at..insert_at, block);
        let mut out = lines.join("\n");
        if body.ends_with('\n') && !out.ends_with('\n') {
            out.push('\n');
        }
        out
    } else {
        let mut out = body.trim_end_matches('\n').to_string();
        out.push_str("\n\n## Notes\n");
        for n in to_add {
            out.push('\n');
            out.push_str(&n);
            out.push('\n');
        }
        out
    }
}

pub fn apply_edits(
    text: &str,
    spec: &EditSpec,
    default_repo: Option<&str>,
) -> Result<(String, Vec<String>)> {
    if let Some(st) = &spec.status {
        if !ALLOWED_STATUS.contains(&st.as_str()) {
            bail!(
                "refused: invalid status {:?} (allowed: {})",
                st,
                ALLOWED_STATUS.join(", ")
            );
        }
    }
    if let Some(ow) = &spec.owner {
        if !owner_slug_re().is_match(ow) || has_secret_shape(ow) {
            bail!("refused: invalid owner slug {:?}", ow);
        }
    }
    if let Some(va) = &spec.verified_at {
        if va.len() != 10 || NaiveDate::parse_from_str(va, "%Y-%m-%d").is_err() {
            bail!("refused: --verified-at must be YYYY-MM-DD");
        }
    }
    if let Some(vc) = &spec.verified_commit {
        if has_secret_shape(vc) || vc.contains('\n') || vc.trim().is_empty() {
            bail!("refused: invalid --verified-commit");
        }
    }
    for p in &spec.add_projects {
        if !project_slug_re().is_match(p) || has_secret_shape(p) {
            bail!("refused: invalid project slug {:?}", p);
        }
    }
    for n in &spec.notes {
        if has_secret_shape(n) || n.contains('\n') || n.contains('\r') {
            bail!("refused: note contains newline or secret-shaped text");
        }
    }

    let (fm_text, _) = split_frontmatter(text)?;
    let before_val: Value = serde_yaml::from_str(fm_text)?;
    let before_fm = before_val
        .as_mapping()
        .ok_or_else(|| anyhow::anyhow!("frontmatter is not a map"))?;
    let fallback_repo = default_repo.or_else(|| {
        get_str(before_fm, "primary_repo")
            .map(str::trim)
            .filter(|s| !s.is_empty())
    });

    let mut lines: Vec<String> = fm_text.split('\n').map(|s| s.to_string()).collect();
    let mut changes: Vec<String> = Vec::new();

    update_prefix_section(
        &mut lines,
        "paths",
        &spec.add_paths,
        &spec.remove_paths,
        "surfaces",
        fallback_repo,
        &mut changes,
    )?;
    update_prefix_section(
        &mut lines,
        "shared_paths",
        &spec.add_shared_paths,
        &spec.remove_shared_paths,
        "paths",
        fallback_repo,
        &mut changes,
    )?;

    if !spec.replace_files.is_empty() || !spec.remove_files.is_empty() {
        if let Some((s, e)) = find_block(&lines, "files") {
            let mut items = parse_string_list(&lines, s, e);
            let mut changed = false;
            for (old_f, new_f) in &spec.replace_files {
                for item in &mut items {
                    if item == old_f {
                        *item = new_f.clone();
                        changed = true;
                        changes.push(format!("files: moved {old_f} -> {new_f}"));
                    }
                }
            }
            for rem in &spec.remove_files {
                let before = items.len();
                items.retain(|it| it != rem);
                if items.len() < before {
                    changed = true;
                    changes.push(format!("files: removed {rem}"));
                }
            }
            if changed {
                let mut deduped = Vec::new();
                for it in items {
                    if !deduped.contains(&it) {
                        deduped.push(it);
                    }
                }
                let fresh = render_string_list("files", &deduped)?;
                lines.splice(s..e, fresh);
            }
        }
    }

    if !spec.add_projects.is_empty() {
        let existing = find_block(&lines, "projects");
        let mut items = match existing {
            Some((s, e)) => parse_string_list(&lines, s, e),
            None => Vec::new(),
        };
        let mut changed = false;
        for proj in &spec.add_projects {
            if !items.iter().any(|x| x == proj) {
                items.push(proj.clone());
                changed = true;
                changes.push(format!("projects: added {proj}"));
            }
        }
        if changed {
            let fresh = render_string_list("projects", &items)?;
            if let Some((s, e)) = existing {
                lines.splice(s..e, fresh);
            } else if let Some((_, e)) = find_block(&lines, "depends_on") {
                lines.splice(e..e, fresh);
            } else {
                lines.extend(fresh);
            }
        }
    }

    if let Some(st) = &spec.status {
        if set_scalar(&mut lines, "status", st, &["area", "name", "id"]) {
            changes.push(format!("status: set to {st}"));
        }
    }
    if let Some(ow) = &spec.owner {
        if set_scalar(&mut lines, "owner", ow, &["status", "area", "name", "id"]) {
            changes.push(format!("owner: set to {ow}"));
        }
    }
    if let Some(va) = &spec.verified_at {
        if set_scalar(
            &mut lines,
            "verified_at",
            va,
            &["projects", "depends_on", "last_check", "checks"],
        ) {
            changes.push(format!("verified_at: {va}"));
        }
    }
    if let Some(vc) = &spec.verified_commit {
        let clean = vc.trim();
        let val = if clean.contains(' ') || clean.contains(':') {
            serde_json::to_string(clean)?
        } else {
            clean.to_string()
        };
        if set_scalar(&mut lines, "verified_commit", &val, &["verified_at"]) {
            changes.push(format!("verified_commit: {clean}"));
        }
    }

    let body = body_after_frontmatter(text);
    let new_body = append_notes(body, &spec.notes, &mut changes);

    if changes.is_empty() {
        return Ok((text.to_string(), changes));
    }

    let new_fm_text = lines.join("\n");
    let after_val: Value = serde_yaml::from_str(&new_fm_text)?;
    let after_fm = after_val
        .as_mapping()
        .ok_or_else(|| anyhow::anyhow!("refused: rewritten frontmatter is not a map"))?;

    for frozen in ["id", "checks", "last_check"] {
        let k = Value::String(frozen.to_string());
        if before_fm.get(&k) != after_fm.get(&k) {
            bail!("refused: invariant violation — {frozen} changed unexpectedly");
        }
    }

    let out = format!("---\n{}\n---\n{}", new_fm_text, new_body);
    Ok((out, changes))
}

pub fn annotate_record(
    ws: &Workspace,
    feature_id: &str,
    spec: &EditSpec,
    features_dir_override: Option<&Path>,
    dry_run: bool,
    reindex: bool,
) -> Result<AnnotateOutput> {
    let (features_dir, is_default) = match features_dir_override {
        Some(d) => (normalize_path(d), false),
        None => (ws.features_dir.clone(), true),
    };
    let record_path = find_record(&ws.map_dir, &features_dir, is_default, feature_id)?;
    let (fm, text) = load_record(&record_path)?;
    if get_str(&fm, "id") != Some(feature_id) {
        bail!("refused: record id does not match file name");
    }

    let (out, changes) = apply_edits(&text, spec, ws.default_repo.as_deref())?;
    let changed = !changes.is_empty();
    let mut reindexed = false;
    if changed && !dry_run {
        atomic_write(&record_path, out.as_bytes())?;
        if reindex && is_default {
            reindexed = rebuild_index_if_changed(ws)?;
        }
    }

    Ok(AnnotateOutput {
        feature_id: feature_id.to_string(),
        record: rel_slash(&record_path, &ws.root),
        changed,
        dry_run,
        reindexed,
        changes,
    })
}

pub fn run(args: AnnotateArgs) -> Result<i32> {
    let ws = args.workspace.resolve()?;
    let def_repo = ws.default_repo.as_deref();
    let mut spec = EditSpec {
        status: args.status,
        owner: args.owner.map(|s| s.trim().to_ascii_lowercase()),
        verified_at: args.verified_at,
        verified_commit: args.verified_commit,
        add_projects: args
            .add_projects
            .into_iter()
            .map(|s| s.trim().to_string())
            .collect(),
        notes: args.notes,
        ..Default::default()
    };
    for raw in &args.add_paths {
        spec.add_paths.push(parse_repo_prefix(raw, def_repo)?);
    }
    for raw in &args.remove_paths {
        spec.remove_paths.push(parse_repo_prefix(raw, def_repo)?);
    }
    for raw in &args.add_shared_paths {
        spec.add_shared_paths
            .push(parse_repo_prefix(raw, def_repo)?);
    }
    for raw in &args.remove_shared_paths {
        spec.remove_shared_paths
            .push(parse_repo_prefix(raw, def_repo)?);
    }

    let res = annotate_record(
        &ws,
        &args.feature_id,
        &spec,
        args.features_dir.as_deref(),
        args.dry_run,
        args.reindex,
    )?;

    if args.json {
        println!("{}", serde_json::to_string_pretty(&res)?);
    } else if !res.changed {
        println!("{}: unchanged", res.feature_id);
    } else {
        let prefix = if res.dry_run { "[dry-run] " } else { "" };
        println!(
            "{}{}: {} change(s){}",
            prefix,
            res.feature_id,
            res.changes.len(),
            if res.reindexed { " (reindexed)" } else { "" }
        );
        for c in &res.changes {
            println!("  - {c}");
        }
    }
    Ok(0)
}
