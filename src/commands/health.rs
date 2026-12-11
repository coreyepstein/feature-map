use crate::records::{check_names, get_str, get_val, load_record, record_paths};
use crate::workspace::{normalize_path, Workspace, WorkspaceArgs};
use anyhow::{bail, Result};
use clap::Args;
use serde::Serialize;
use serde_json::Value as JsonValue;
use serde_yaml::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Args)]
pub struct HealthArgs {
    #[command(flatten)]
    pub workspace: WorkspaceArgs,

    /// Read records from an alternate features directory
    #[arg(long)]
    pub features_dir: Option<PathBuf>,

    /// Output JSON (default prints JSON)
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct HealthReport {
    pub records: usize,
    pub states: BTreeMap<String, usize>,
    pub no_check_any_state: usize,
    pub no_check_by_area: BTreeMap<String, [usize; 2]>,
    pub no_check_by_neighborhood: BTreeMap<String, [usize; 2]>,
}

pub fn health_state(fm: &serde_yaml::Mapping) -> &'static str {
    let status = get_str(fm, "status").unwrap_or("");
    if status == "retired" {
        return "retired";
    }
    if matches!(status, "idea" | "in-build") {
        return "planned";
    }
    if let Some(Value::Mapping(lc)) = get_val(fm, "last_check") {
        match get_str(lc, "result") {
            Some("pass") => return "pass",
            Some("fail") => return "fail",
            _ => {}
        }
    }
    if !check_names(fm).is_empty() {
        "never"
    } else {
        "none"
    }
}

pub fn compute_health(
    ws: &Workspace,
    features_dir_override: Option<&Path>,
) -> Result<HealthReport> {
    let features_dir = features_dir_override
        .map(normalize_path)
        .unwrap_or_else(|| ws.features_dir.clone());
    if !features_dir.is_dir() {
        bail!(
            "features directory does not exist: {}",
            features_dir.display()
        );
    }

    let mut hoods: BTreeMap<String, String> = BTreeMap::new();
    let pos_path = ws.view_dir.join("positions.json");
    if let Ok(text) = fs::read_to_string(&pos_path) {
        if let Ok(val) = serde_json::from_str::<JsonValue>(&text) {
            if let Some(obj) = val.get("neighborhoods").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if let Some(s) = v.as_str() {
                        hoods.insert(k.clone(), s.to_string());
                    }
                }
            }
        }
    }

    let mut totals: BTreeMap<String, usize> = BTreeMap::new();
    for k in ["pass", "fail", "never", "none", "planned", "retired"] {
        totals.insert(k.to_string(), 0);
    }
    let mut no_check = 0usize;
    let mut per_hood: BTreeMap<String, usize> = BTreeMap::new();
    let mut hood_size: BTreeMap<String, usize> = BTreeMap::new();
    let mut per_area: BTreeMap<String, usize> = BTreeMap::new();
    let mut area_size: BTreeMap<String, usize> = BTreeMap::new();

    for path in record_paths(&features_dir) {
        let (fm, _) = load_record(&path)?;
        let st = health_state(&fm);
        *totals.entry(st.to_string()).or_insert(0) += 1;
        let fid = get_str(&fm, "id").unwrap_or("");
        let area = get_str(&fm, "area").unwrap_or("unknown").to_string();
        let hood = hoods
            .get(fid)
            .cloned()
            .unwrap_or_else(|| "(not placed)".to_string());
        *hood_size.entry(hood.clone()).or_insert(0) += 1;
        *area_size.entry(area.clone()).or_insert(0) += 1;
        if check_names(&fm).is_empty() {
            no_check += 1;
            *per_hood.entry(hood).or_insert(0) += 1;
            *per_area.entry(area).or_insert(0) += 1;
        }
    }

    let total_records: usize = totals.values().sum();
    let mut no_check_by_neighborhood = BTreeMap::new();
    for (h, sz) in hood_size {
        let nc = *per_hood.get(&h).unwrap_or(&0);
        no_check_by_neighborhood.insert(h, [nc, sz]);
    }
    let mut no_check_by_area = BTreeMap::new();
    for (a, sz) in area_size {
        let nc = *per_area.get(&a).unwrap_or(&0);
        no_check_by_area.insert(a, [nc, sz]);
    }

    Ok(HealthReport {
        records: total_records,
        states: totals,
        no_check_any_state: no_check,
        no_check_by_area,
        no_check_by_neighborhood,
    })
}

pub fn run(args: HealthArgs) -> Result<i32> {
    let ws = args.workspace.resolve()?;
    let report = compute_health(&ws, args.features_dir.as_deref())?;
    let _ = args.json;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(0)
}
