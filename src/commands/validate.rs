use crate::index::rebuild_index_if_changed;
use crate::records::{
    atomic_write, get_str, get_val, has_secret_shape, last_check_problem, load_record,
    record_paths, ALLOWED_STATUS,
};
use crate::workspace::{normalize_path, rel_slash, Workspace, WorkspaceArgs};
use anyhow::{bail, Result};
use clap::Args;
use serde::Serialize;
use serde_yaml::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Args)]
pub struct ValidateArgs {
    #[command(flatten)]
    pub workspace: WorkspaceArgs,

    /// Check an alternate features directory (does not write state/fill-report.json)
    #[arg(long)]
    pub features_dir: Option<PathBuf>,

    /// Validate a single record file path (fast mode; skips fill-report.json)
    #[arg(long)]
    pub file: Option<PathBuf>,

    /// Rebuild index.json atomically when validation passes
    #[arg(long)]
    pub reindex: bool,

    /// Emit compact JSON status only
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AreaStats {
    pub records: usize,
    pub with_paths: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct LastCheckStats {
    pub pass: usize,
    pub fail: usize,
    pub none: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct FillReport {
    pub records: usize,
    pub records_with_paths: usize,
    pub records_with_empty_paths: Vec<String>,
    pub records_with_shared_paths: usize,
    pub records_with_checks_none: usize,
    pub by_status: BTreeMap<String, usize>,
    pub last_check: LastCheckStats,
    pub by_area: BTreeMap<String, AreaStats>,
    pub validation_errors: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ValidateOutput {
    pub ok: bool,
    pub records: usize,
    pub validation_errors: usize,
    pub errors: Vec<String>,
    pub reindexed: bool,
    pub report: FillReport,
}

fn parse_validated_path_item(
    item: &Value,
    default_repo: Option<&str>,
    strict_map_keys: bool,
) -> Option<(String, String)> {
    match item {
        Value::Mapping(m) => {
            if strict_map_keys {
                let allowed_len = if m.contains_key(Value::String("repo".into())) {
                    2
                } else {
                    1
                };
                if m.len() != allowed_len {
                    return None;
                }
            }
            let repo = match get_str(m, "repo") {
                Some(r) if !r.trim().is_empty() => Some(r.trim().to_ascii_lowercase()),
                Some(_) => return None,
                None => default_repo.map(|s| s.to_ascii_lowercase()),
            };
            let prefix = get_str(m, "prefix")
                .map(str::trim)
                .filter(|s| !s.is_empty());
            match (repo, prefix) {
                (Some(r), Some(p)) => Some((r, p.to_string())),
                _ => None,
            }
        }
        Value::String(s) => {
            let p = s.trim();
            match default_repo {
                Some(r) if !p.is_empty() => Some((r.to_ascii_lowercase(), p.to_string())),
                _ => None,
            }
        }
        _ => None,
    }
}

pub fn validate_workspace(
    ws: &Workspace,
    features_dir_override: Option<&Path>,
    single_file_override: Option<&Path>,
    reindex: bool,
) -> Result<ValidateOutput> {
    let single_file = single_file_override.map(normalize_path);
    let (feat_dir, write_report) = match features_dir_override {
        Some(dir) => (normalize_path(dir), false),
        None => (ws.features_dir.clone(), single_file.is_none()),
    };
    if !feat_dir.is_dir() {
        bail!("features directory does not exist: {}", feat_dir.display());
    }
    let files_to_check: Vec<PathBuf> = if let Some(sf) = &single_file {
        if !sf.exists() && fs::symlink_metadata(sf).is_err() {
            bail!("record file does not exist: {}", sf.display());
        }
        vec![sf.clone()]
    } else {
        record_paths(&feat_dir)
    };
    let base = if write_report {
        ws.map_dir.clone()
    } else {
        feat_dir.clone()
    };
    let feat_real = fs::canonicalize(&feat_dir).ok();

    let allowed_status: HashSet<&str> = ALLOWED_STATUS.iter().copied().collect();
    let mut errors: Vec<String> = Vec::new();
    let mut areas: BTreeMap<String, usize> = BTreeMap::new();
    let mut with_paths: BTreeMap<String, usize> = BTreeMap::new();
    let mut status_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut lc_pass = 0usize;
    let mut lc_fail = 0usize;
    let mut checks_none = 0usize;
    let mut empty_paths: Vec<String> = Vec::new();
    let mut total = 0usize;
    let mut filled = 0usize;
    let mut shared = 0usize;
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    let mut merged: Vec<(String, String, String, Option<String>)> = Vec::new();

    for path in files_to_check {
        total += 1;
        let area = path
            .parent()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        *areas.entry(area.clone()).or_insert(0) += 1;
        let rel = rel_slash(&path, &base);

        if let Ok(meta) = fs::symlink_metadata(&path) {
            if meta.file_type().is_symlink() {
                errors.push(format!("{}: record file must not be a symlink", rel));
                continue;
            }
        }
        if let (Some(ref fr), Ok(real)) = (&feat_real, fs::canonicalize(&path)) {
            if !real.starts_with(fr) {
                errors.push(format!(
                    "{}: record resolves outside the features directory",
                    rel
                ));
                continue;
            }
        }

        let (fm, text) = match load_record(&path) {
            Ok(pair) => pair,
            Err(e) => {
                errors.push(format!("{}: does not parse ({})", rel, e));
                continue;
            }
        };

        let file_stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let rid = get_str(&fm, "id").unwrap_or("").to_string();
        if rid != file_stem {
            errors.push(format!("{}: id does not match the file name", rel));
        }
        if get_str(&fm, "area") != Some(area.as_str()) {
            errors.push(format!("{}: area does not match the folder", rel));
        }

        let st_str = get_str(&fm, "status").unwrap_or("None").to_string();
        *status_counts.entry(st_str.clone()).or_insert(0) += 1;
        if !allowed_status.contains(st_str.as_str()) {
            errors.push(format!("{}: status is not an allowed word", rel));
        }

        match get_val(&fm, "checks") {
            Some(Value::String(s)) if s == "none" => {
                checks_none += 1;
            }
            Some(Value::Sequence(seq)) if !seq.is_empty() => {
                let valid = seq.iter().all(|c| {
                    let Some(m) = c.as_mapping() else {
                        return false;
                    };
                    if m.len() != 2 {
                        return false;
                    }
                    let name_ok = get_str(m, "name").is_some_and(|s| !s.trim().is_empty());
                    let run_ok = get_str(m, "run").is_some_and(|s| !s.trim().is_empty());
                    name_ok && run_ok
                });
                if !valid {
                    errors.push(format!(
                        "{}: checks is neither none nor a list of {{name, run}}",
                        rel
                    ));
                }
            }
            _ => {
                errors.push(format!(
                    "{}: checks is neither none nor a list of {{name, run}}",
                    rel
                ));
            }
        }

        let fallback_repo = ws.default_repo.as_deref().or_else(|| {
            get_str(&fm, "primary_repo")
                .map(str::trim)
                .filter(|s| !s.is_empty())
        });

        let mut own_pairs: HashSet<(String, String)> = HashSet::new();
        match get_val(&fm, "paths") {
            Some(Value::Sequence(seq)) => {
                let mut bad = false;
                for p in seq {
                    if let Some(pair) = parse_validated_path_item(p, fallback_repo, false) {
                        own_pairs.insert(pair);
                    } else {
                        bad = true;
                    }
                }
                if bad {
                    errors.push(format!("{}: a paths entry lacks repo or prefix", rel));
                }
                if !seq.is_empty() {
                    filled += 1;
                    *with_paths.entry(area.clone()).or_insert(0) += 1;
                } else {
                    empty_paths.push(rid.clone());
                }
            }
            _ => {
                errors.push(format!("{}: paths is missing or not a list", rel));
            }
        }

        if let Some(sp_val) = get_val(&fm, "shared_paths") {
            let mut sp_pairs: HashSet<(String, String)> = HashSet::new();
            let valid = match sp_val {
                Value::Sequence(seq) if !seq.is_empty() => seq.iter().all(|p| {
                    if let Some(pair) = parse_validated_path_item(p, fallback_repo, true) {
                        sp_pairs.insert(pair);
                        true
                    } else {
                        false
                    }
                }),
                _ => false,
            };
            if !valid {
                errors.push(format!(
                    "{}: shared_paths is not a non-empty list of {{repo, prefix}}",
                    rel
                ));
            } else {
                shared += 1;
                if own_pairs.intersection(&sp_pairs).next().is_some() {
                    errors.push(format!(
                        "{}: a prefix is in both paths and shared_paths",
                        rel
                    ));
                }
            }
        }

        if let Some(pr_val) = get_val(&fm, "projects") {
            let valid = match pr_val {
                Value::Sequence(seq) => {
                    let mut uniq = HashSet::new();
                    seq.iter().all(|item| {
                        item.as_str().is_some_and(|s| {
                            !s.trim().is_empty() && !s.contains('\n') && uniq.insert(s)
                        })
                    })
                }
                _ => false,
            };
            if !valid {
                errors.push(format!(
                    "{}: projects is not a list of distinct project ids",
                    rel
                ));
            }
        }

        if let Some(problem) = last_check_problem(&fm) {
            errors.push(format!("{}: {}", rel, problem));
        } else if let Some(Value::Mapping(lc)) = get_val(&fm, "last_check") {
            match get_str(lc, "result") {
                Some("pass") => lc_pass += 1,
                Some("fail") => lc_fail += 1,
                _ => {}
            }
        }

        if has_secret_shape(&text) {
            errors.push(format!("{}: text matches a secret shape", rel));
        }

        seen.insert(rid.clone(), st_str.clone());
        if let Some(mi_val) = get_val(&fm, "merged_into") {
            merged.push((rel, rid, st_str, mi_val.as_str().map(str::to_string)));
        }
    }

    for (where_rel, rid, st, target_opt) in merged {
        if st != "retired" {
            errors.push(format!(
                "{}: merged_into on a record that is not retired",
                where_rel
            ));
        }
        if single_file.is_none() {
            match target_opt {
                Some(target) if seen.contains_key(&target) && target != rid => {
                    if seen.get(&target).map(String::as_str) == Some("retired") {
                        errors.push(format!(
                            "{}: merged_into points at a retired record",
                            where_rel
                        ));
                    }
                }
                _ => {
                    errors.push(format!(
                        "{}: merged_into is not the id of another record",
                        where_rel
                    ));
                }
            }
        }
    }

    empty_paths.sort();
    let mut by_area = BTreeMap::new();
    for (a, count) in areas {
        by_area.insert(
            a.clone(),
            AreaStats {
                records: count,
                with_paths: *with_paths.get(&a).unwrap_or(&0),
            },
        );
    }

    let report = FillReport {
        records: total,
        records_with_paths: filled,
        records_with_empty_paths: empty_paths,
        records_with_shared_paths: shared,
        records_with_checks_none: checks_none,
        by_status: status_counts,
        last_check: LastCheckStats {
            pass: lc_pass,
            fail: lc_fail,
            none: total.saturating_sub(lc_pass + lc_fail),
        },
        by_area,
        validation_errors: errors.len(),
    };

    if write_report {
        fs::create_dir_all(&ws.state_dir)?;
        let json_text = serde_json::to_string_pretty(&report)?;
        atomic_write(
            &ws.state_dir.join("fill-report.json"),
            format!("{json_text}\n").as_bytes(),
        )?;
    }

    let mut reindexed = false;
    if errors.is_empty() && reindex {
        reindexed = rebuild_index_if_changed(ws)?;
    }

    Ok(ValidateOutput {
        ok: errors.is_empty(),
        records: total,
        validation_errors: errors.len(),
        errors,
        reindexed,
        report,
    })
}

pub fn run(args: ValidateArgs) -> Result<i32> {
    let ws = args.workspace.resolve()?;
    let out = validate_workspace(
        &ws,
        args.features_dir.as_deref(),
        args.file.as_deref(),
        args.reindex,
    )?;

    if args.json {
        let compact = serde_json::json!({
            "ok": out.ok,
            "records": out.records,
            "validation_errors": out.validation_errors,
            "errors": out.errors,
            "reindexed": out.reindexed,
        });
        println!("{}", compact);
        return Ok(if out.ok { 0 } else { 1 });
    }

    for e in &out.errors {
        println!("FAIL {}", e);
    }
    println!("{}", serde_json::to_string_pretty(&out.report)?);
    println!(
        "validation: {} ({} records, {} errors){}",
        if out.ok { "passed" } else { "FAILED" },
        out.records,
        out.validation_errors,
        if out.reindexed { " [reindexed]" } else { "" }
    );
    Ok(if out.ok { 0 } else { 1 })
}
