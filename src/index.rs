use crate::graph::load_graph;
use crate::ignore::load_ignore_entries;
use crate::records::{
    atomic_write, extract_path_entries, get_str, get_val, load_record, record_paths, unsafe_text_re,
};
use crate::workspace::{normalize_path, rel_slash, Workspace, WorkspaceArgs};
use anyhow::Result;
use clap::Args;
use regex::Regex;
use serde::Serialize;
use serde_json::Value as JsonValue;
use serde_yaml::Value as YamlValue;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

pub const SCHEMA: &str = "feature-map-index.v1";

#[derive(Debug, Args)]
pub struct IndexArgs {
    #[command(flatten)]
    pub workspace: WorkspaceArgs,

    /// Exit 1 if the index on disk differs from a fresh build (writes nothing)
    #[arg(long)]
    pub check: bool,

    /// Output path (defaults to <map_dir>/index.json)
    #[arg(long)]
    pub out: Option<PathBuf>,
}

fn repo_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[a-z0-9][a-z0-9._-]*$").unwrap())
}

#[derive(Debug, Clone, Serialize)]
struct AlsoUsedByEntry {
    repo: String,
    prefix: String,
    ids: Vec<String>,
}

#[derive(Debug, Serialize)]
struct FeatureByIdEntry {
    name: String,
    desc: String,
    status: String,
    links: Vec<String>,
    checks: Vec<String>,
    record: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    merged_into: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    owner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_check: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    surfaces: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    also_used_by: Option<Vec<AlsoUsedByEntry>>,
}

fn owners_of(prefixes: &BTreeMap<String, Vec<String>>, shared_prefix: &str) -> Vec<String> {
    let path = shared_prefix.trim_end_matches('/');
    let mut best: Option<&String> = None;
    for p in prefixes.keys() {
        let matched = if p == shared_prefix {
            true
        } else if p.ends_with('/') {
            path.starts_with(p.as_str())
        } else {
            path == p || path.starts_with(&format!("{}/", p))
        };
        if matched {
            let key = (p.trim_end_matches('/').len(), p.as_str());
            let better = match best {
                None => true,
                Some(b) => key > (b.trim_end_matches('/').len(), b.as_str()),
            };
            if better {
                best = Some(p);
            }
        }
    }
    match best {
        None => Vec::new(),
        Some(b) => {
            let mut ids = prefixes.get(b).cloned().unwrap_or_default();
            ids.sort();
            ids
        }
    }
}

pub fn build_index_text(ws: &Workspace) -> Result<(String, JsonValue)> {
    let graph = load_graph(ws, None);
    let nodes = &graph.nodes;

    let mut known_repos_set: BTreeSet<String> = ws.repos.keys().cloned().collect();
    for n in nodes.values() {
        if n.kind == "repo" {
            if let Some(rn) = &n.repo_name {
                let rnl = rn.to_ascii_lowercase();
                if repo_re().is_match(&rnl) {
                    known_repos_set.insert(rnl);
                }
            }
        }
    }
    let known_repos: Vec<String> = known_repos_set.into_iter().collect();

    let mut records: BTreeMap<String, (serde_yaml::Mapping, String)> = BTreeMap::new();
    for path in record_paths(&ws.features_dir) {
        let Ok((fm, _)) = load_record(&path) else {
            continue;
        };
        let file_stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        if let Some(fid) = get_str(&fm, "id") {
            if fid == file_stem {
                records.insert(fid.to_string(), (fm, rel_slash(&path, &ws.root)));
            }
        }
    }

    let mut withheld = 0usize;
    let mut safe_str = |raw: &str| -> String {
        let cleaned = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if unsafe_text_re().is_match(&cleaned) {
            withheld += 1;
            String::new()
        } else {
            cleaned
        }
    };

    let mut claims: HashMap<String, BTreeSet<(String, String)>> = HashMap::new();
    let mut uses: HashMap<String, BTreeSet<(String, String)>> = HashMap::new();

    for (fid, (fm, _)) in &records {
        let cset: BTreeSet<(String, String)> =
            extract_path_entries(fm, "paths", ws.default_repo.as_deref())
                .into_iter()
                .collect();
        let uset: BTreeSet<(String, String)> =
            extract_path_entries(fm, "shared_paths", ws.default_repo.as_deref())
                .into_iter()
                .filter(|pair| !cset.contains(pair))
                .collect();
        claims.insert(fid.clone(), cset);
        uses.insert(fid.clone(), uset);
    }

    let kept: BTreeSet<String> = records
        .iter()
        .filter(|(fid, (fm, _))| {
            let is_retired = get_str(fm, "status") == Some("retired");
            let has_claims = !claims.get(*fid).map(|s| s.is_empty()).unwrap_or(true);
            !is_retired || has_claims
        })
        .map(|(fid, _)| fid.clone())
        .collect();

    let mut merged: BTreeMap<String, String> = BTreeMap::new();
    for (fid, (fm, _)) in &records {
        if get_str(fm, "status") == Some("retired") {
            if let Some(target) = get_str(fm, "merged_into") {
                let t = target.trim();
                if kept.contains(t) && t != fid {
                    merged.insert(fid.clone(), t.to_string());
                }
            }
        }
    }

    let mut all_fids: BTreeSet<String> = kept.clone();
    all_fids.extend(merged.keys().cloned());

    let mut by_repo: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    let mut by_id: BTreeMap<String, FeatureByIdEntry> = BTreeMap::new();

    for fid in &all_fids {
        let (fm, record_path) = &records[fid];
        if let Some(cset) = claims.get(fid) {
            for (repo, prefix) in cset {
                let check_str = format!("{} {}", repo, prefix);
                if !unsafe_text_re().is_match(&check_str) {
                    by_repo
                        .entry(repo.clone())
                        .or_default()
                        .entry(prefix.clone())
                        .or_default()
                        .push(fid.clone());
                }
            }
        }
        let name = safe_str(get_str(fm, "name").unwrap_or(""));
        let desc_raw = nodes.get(fid).map(|n| n.desc.as_str()).unwrap_or("");
        let desc = safe_str(desc_raw);
        let status = get_str(fm, "status").unwrap_or("").to_string();

        let mut links_set = BTreeSet::new();
        if let Some(YamlValue::Sequence(seq)) = get_val(fm, "depends_on") {
            for d in seq {
                if let Some(ds) = d.as_str() {
                    if kept.contains(ds) && ds != fid {
                        links_set.insert(ds.to_string());
                    }
                }
            }
        }

        let mut checks_vec = Vec::new();
        if let Some(YamlValue::Sequence(seq)) = get_val(fm, "checks") {
            for c in seq {
                if let Some(m) = c.as_mapping() {
                    if let Some(cn) = get_str(m, "name") {
                        let clean_cn = safe_str(cn);
                        if !clean_cn.is_empty() {
                            checks_vec.push(clean_cn);
                        }
                    }
                }
            }
        }

        let owner = get_str(fm, "owner")
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("unknown"))
            .map(&mut safe_str)
            .filter(|s| !s.is_empty());

        let last_check = get_val(fm, "last_check")
            .and_then(|v| v.as_mapping())
            .and_then(|m| get_str(m, "result"))
            .filter(|r| matches!(*r, "pass" | "fail"))
            .map(str::to_string);

        let mut surfaces_vec = Vec::new();
        if let Some(YamlValue::Sequence(seq)) = get_val(fm, "surfaces") {
            for item in seq {
                if surfaces_vec.len() >= 8 {
                    break;
                }
                if let Some(m) = item.as_mapping() {
                    if let Some(sn) = get_str(m, "name") {
                        let clean = safe_str(sn);
                        if !clean.is_empty() && !surfaces_vec.contains(&clean) {
                            surfaces_vec.push(clean);
                        }
                    }
                }
            }
        }
        let surfaces = (!surfaces_vec.is_empty()).then_some(surfaces_vec);

        by_id.insert(
            fid.clone(),
            FeatureByIdEntry {
                name,
                desc,
                status,
                links: links_set.into_iter().collect(),
                checks: checks_vec,
                record: record_path.clone(),
                merged_into: merged.get(fid).cloned(),
                owner,
                last_check,
                surfaces,
                also_used_by: None,
            },
        );
    }

    let mut shared: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    let mut ownerless = 0usize;
    for fid in &kept {
        if let Some(uset) = uses.get(fid) {
            for (repo, prefix) in uset {
                let check_str = format!("{} {}", repo, prefix);
                if !unsafe_text_re().is_match(&check_str) {
                    shared
                        .entry(repo.clone())
                        .or_default()
                        .entry(prefix.clone())
                        .or_default()
                        .push(fid.clone());
                }
            }
        }
    }

    for (repo, pref_map) in &shared {
        let repo_claims = by_repo.get(repo);
        for (prefix, users) in pref_map {
            let owners = match repo_claims {
                Some(rc) => owners_of(rc, prefix),
                None => Vec::new(),
            };
            if owners.is_empty() {
                ownerless += 1;
            }
            for owner in owners {
                let filtered: Vec<String> = users
                    .iter()
                    .filter(|u| u.as_str() != owner.as_str())
                    .cloned()
                    .collect();
                if !filtered.is_empty() {
                    if let Some(entry) = by_id.get_mut(&owner) {
                        entry
                            .also_used_by
                            .get_or_insert_with(Vec::new)
                            .push(AlsoUsedByEntry {
                                repo: repo.clone(),
                                prefix: prefix.clone(),
                                ids: filtered,
                            });
                    }
                }
            }
        }
    }

    let ignore = load_ignore_entries(ws);

    // Deterministic line-per-entry JSON for clean git diffs.
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!(
        "{{\"schema\":{},\"repos\":{},\"features\":{{\"paths\":{{",
        serde_json::to_string(SCHEMA)?,
        serde_json::to_string(&known_repos)?
    ));
    let repo_keys: Vec<&String> = by_repo.keys().collect();
    for (i, r) in repo_keys.iter().enumerate() {
        let comma = if i + 1 < repo_keys.len() { "," } else { "" };
        lines.push(format!(
            "{}:{}{}",
            serde_json::to_string(r)?,
            serde_json::to_string(&by_repo[*r])?,
            comma
        ));
    }
    lines.push("},\"by_id\":{".to_string());
    let fid_keys: Vec<&String> = by_id.keys().collect();
    for (i, f) in fid_keys.iter().enumerate() {
        let comma = if i + 1 < fid_keys.len() { "," } else { "" };
        lines.push(format!(
            "{}:{}{}",
            serde_json::to_string(f)?,
            serde_json::to_string(&by_id[*f])?,
            comma
        ));
    }
    lines.push("},\"shared\":{".to_string());
    let shared_keys: Vec<&String> = shared.keys().collect();
    for (i, r) in shared_keys.iter().enumerate() {
        let comma = if i + 1 < shared_keys.len() { "," } else { "" };
        lines.push(format!(
            "{}:{}{}",
            serde_json::to_string(r)?,
            serde_json::to_string(&shared[*r])?,
            comma
        ));
    }
    lines.push(format!(
        "}},\"ignore\":{}}}}}",
        serde_json::to_string(&ignore)?
    ));

    let text = format!("{}\n", lines.join("\n"));
    let prefixes_count: usize = by_repo.values().map(|m| m.len()).sum();
    let shared_prefixes: usize = shared.values().map(|m| m.len()).sum();
    let merged_count = by_id.values().filter(|f| f.merged_into.is_some()).count();

    let stats = serde_json::json!({
        "bytes": text.len(),
        "features": by_id.len(),
        "prefixes": prefixes_count,
        "withheld_strings": withheld,
        "shared_prefixes": shared_prefixes,
        "shared_without_owner": ownerless,
        "merged_into": merged_count,
        "ignore_entries": ignore.len(),
    });

    Ok((text, stats))
}

pub fn load_or_build_index(ws: &Workspace) -> Result<JsonValue> {
    if ws.index_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&ws.index_path) {
            if let Ok(doc) = serde_json::from_str::<JsonValue>(&raw) {
                if doc.get("schema").and_then(JsonValue::as_str) == Some(SCHEMA) {
                    return Ok(doc);
                }
            }
        }
    }
    let (text, _) = build_index_text(ws)?;
    Ok(serde_json::from_str(&text)?)
}

pub fn rebuild_index_if_changed(ws: &Workspace) -> Result<bool> {
    let (idx_text, _) = build_index_text(ws)?;
    let prev = fs::read_to_string(&ws.index_path).ok();
    if prev.as_deref() != Some(idx_text.as_str()) {
        atomic_write(&ws.index_path, idx_text.as_bytes())?;
        Ok(true)
    } else {
        Ok(false)
    }
}

pub fn run(args: IndexArgs) -> Result<i32> {
    let ws = args.workspace.resolve()?;
    let out_path = args
        .out
        .map(|p| normalize_path(&p))
        .unwrap_or_else(|| ws.index_path.clone());

    let (text, mut summary) = build_index_text(&ws)?;
    let current = fs::read_to_string(&out_path).ok();
    let changed = current.as_deref() != Some(text.as_str());

    if let Some(obj) = summary.as_object_mut() {
        obj.insert(
            "out".into(),
            serde_json::json!(rel_slash(&out_path, &ws.root)),
        );
        obj.insert("changed".into(), serde_json::json!(changed));
    }

    if args.check {
        println!("{}", serde_json::to_string(&summary)?);
        return Ok(if changed { 1 } else { 0 });
    }

    if changed {
        atomic_write(&out_path, text.as_bytes())?;
    }

    println!("{}", serde_json::to_string(&summary)?);
    Ok(0)
}
