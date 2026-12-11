use crate::commands::health::health_state;
use crate::commands::which::matches_prefix;
use crate::records::{
    body_after_frontmatter, extract_path_entries, get_str, get_val, record_paths, scalar_to_string,
    split_frontmatter,
};
use crate::workspace::{normalize_path, rel_slash, Workspace};
use serde::Serialize;
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct GraphNode {
    pub id: String,
    /// `"feature"`, `"resource"`, or `"repo"`
    pub kind: String,
    /// `"feature"`, `"repo"`, or resource kind (`"service"`, `"database"`, `"app"`, `"infra"`, `"package"`, ...)
    #[serde(rename = "type")]
    pub node_type: String,
    pub name: String,
    pub desc: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary_repo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repos: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub github: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verified_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verified_commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paths: Option<Vec<BTreeMap<String, String>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shared_paths: Option<Vec<BTreeMap<String, String>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surfaces: Option<Vec<serde_json::Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checks: Option<Vec<BTreeMap<String, String>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checks_none: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_check: Option<BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depends_on: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runs_on: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merged_into: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub projects: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runtime: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health_check: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deploys_from: Option<BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_hosts: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record: Option<String>,
    #[serde(skip_serializing)]
    pub files: Vec<String>,
    #[serde(skip_serializing)]
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct GraphEdge {
    pub source: String,
    pub target: String,
    /// `"depends_on"`, `"dependencies"`, `"runs_on"`, `"in_repo"`, `"deploys_from"`, or `"shared_path"`
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AreaSummary {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desc: Option<String>,
    pub count: usize,
    pub live: usize,
    pub unverified: usize,
    pub in_build: usize,
    pub idea: usize,
    pub retired: usize,
    pub internal: usize,
    pub failing: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct GraphStats {
    pub features: usize,
    pub resources: usize,
    pub repos: usize,
    pub edges: usize,
    pub by_status: BTreeMap<String, usize>,
    pub by_health: BTreeMap<String, usize>,
}

#[derive(Debug, Clone)]
pub struct LoadedGraph {
    pub nodes: BTreeMap<String, GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub areas: Vec<AreaSummary>,
    pub stats: GraphStats,
    pub problems: Vec<String>,
    pub dangling: Vec<(String, String, String)>,
}

fn s_opt(v: Option<&Value>) -> String {
    v.map(scalar_to_string).unwrap_or_default()
}

fn lst(v: Option<&Value>) -> Vec<String> {
    let Some(v) = v else { return Vec::new() };
    match v {
        Value::Null => Vec::new(),
        Value::Sequence(seq) => seq
            .iter()
            .map(scalar_to_string)
            .filter(|x| !x.is_empty())
            .collect(),
        other => {
            let x = scalar_to_string(other);
            if x.is_empty() {
                Vec::new()
            } else {
                vec![x]
            }
        }
    }
}

fn maps(v: Option<&Value>, keys: &[&str]) -> Vec<BTreeMap<String, String>> {
    let Some(v) = v else { return Vec::new() };
    let items: Vec<&Value> = match v {
        Value::Mapping(_) => vec![v],
        Value::Sequence(seq) => seq.iter().collect(),
        _ => return Vec::new(),
    };
    let mut out = Vec::new();
    for item in items {
        if let Value::Mapping(m) = item {
            let mut row = BTreeMap::new();
            for &k in keys {
                let val = s_opt(m.get(Value::String(k.to_string())));
                if !val.is_empty() {
                    row.insert(k.to_string(), val);
                }
            }
            if !row.is_empty() {
                out.push(row);
            }
        }
    }
    out
}

fn surfaces_values(v: Option<&Value>) -> Vec<serde_json::Value> {
    let Some(Value::Sequence(seq)) = v else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in seq {
        match item {
            Value::String(s) => {
                let t = s.trim();
                if !t.is_empty() {
                    out.push(serde_json::Value::String(t.to_string()));
                }
            }
            Value::Mapping(m) => {
                let mut row = serde_json::Map::new();
                for k in ["kind", "name"] {
                    let val = s_opt(m.get(Value::String(k.to_string())));
                    if !val.is_empty() {
                        row.insert(k.to_string(), serde_json::Value::String(val));
                    }
                }
                if !row.is_empty() {
                    out.push(serde_json::Value::Object(row));
                }
            }
            _ => {}
        }
    }
    out
}

fn pairs_to_maps(pairs: &[(String, String)]) -> Vec<BTreeMap<String, String>> {
    pairs
        .iter()
        .map(|(r, p)| {
            let mut m = BTreeMap::new();
            m.insert("repo".to_string(), r.clone());
            m.insert("prefix".to_string(), p.clone());
            m
        })
        .collect()
}

pub fn load_graph(ws: &Workspace, features_dir_override: Option<&Path>) -> LoadedGraph {
    let feat_root = features_dir_override
        .map(normalize_path)
        .unwrap_or_else(|| ws.features_dir.clone());
    let mut problems = Vec::new();

    struct FeatMeta {
        node: GraphNode,
        runs_on: Vec<String>,
        depends_on: Vec<String>,
        owned_paths: Vec<(String, String)>,
        shared_paths: Vec<(String, String)>,
    }

    let mut features: BTreeMap<String, FeatMeta> = BTreeMap::new();
    let mut by_status: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_health: BTreeMap<String, usize> = BTreeMap::new();
    for k in ["pass", "fail", "never", "none", "planned", "retired"] {
        by_health.insert(k.to_string(), 0);
    }

    // 1. Features
    for path in record_paths(&feat_root) {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let fm_str = match split_frontmatter(&text) {
            Ok((s, _)) => s,
            Err(_) => {
                problems.push(format!("no frontmatter: {}", rel_slash(&path, &ws.root)));
                continue;
            }
        };
        let fm_val: Value = match serde_yaml::from_str(fm_str) {
            Ok(v) => v,
            Err(e) => {
                let first = e.to_string().lines().next().unwrap_or("").to_string();
                problems.push(format!(
                    "unreadable YAML: {} ({first})",
                    rel_slash(&path, &ws.root)
                ));
                continue;
            }
        };
        let fm = match fm_val {
            Value::Null => serde_yaml::Mapping::new(),
            Value::Mapping(m) => m,
            _ => {
                problems.push(format!(
                    "frontmatter is not a map: {}",
                    rel_slash(&path, &ws.root)
                ));
                continue;
            }
        };
        let file_stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let area_dir = path
            .parent()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let fid_raw = s_opt(fm.get(Value::String("id".into())));
        let fid = if fid_raw.is_empty() {
            file_stem
        } else {
            fid_raw
        };
        if features.contains_key(&fid) {
            problems.push(format!("duplicate feature id: {}", fid));
            continue;
        }

        let body = body_after_frontmatter(&text);
        let mut desc = String::new();
        for line in body.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() && !trimmed.starts_with('#') {
                desc = trimmed.to_string();
                break;
            }
        }

        let status_raw = s_opt(fm.get(Value::String("status".into())));
        let status = if status_raw.is_empty() {
            "unverified".to_string()
        } else {
            status_raw
        };
        let health = health_state(&fm).to_string();
        *by_status.entry(status.clone()).or_insert(0) += 1;
        *by_health.entry(health.clone()).or_insert(0) += 1;

        let name_raw = s_opt(fm.get(Value::String("name".into())));
        let name = if name_raw.is_empty() {
            fid.clone()
        } else {
            name_raw
        };
        let area_raw = s_opt(fm.get(Value::String("area".into())));
        let area = if area_raw.is_empty() {
            area_dir
        } else {
            area_raw
        };
        let owner_raw = s_opt(fm.get(Value::String("owner".into())));
        let owner = if owner_raw.is_empty() {
            "unknown".to_string()
        } else {
            owner_raw
        };

        let owned_paths = extract_path_entries(&fm, "paths", ws.default_repo.as_deref());
        let shared_paths = extract_path_entries(&fm, "shared_paths", ws.default_repo.as_deref());

        let primary_repo = get_str(&fm, "primary_repo")
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .or_else(|| owned_paths.first().map(|(r, _)| r.clone()))
            .or_else(|| ws.default_repo.clone());

        let mut repo_set: BTreeSet<String> = lst(get_val(&fm, "repos"))
            .into_iter()
            .map(|r| r.to_ascii_lowercase())
            .collect();
        if let Some(ref pr) = primary_repo {
            repo_set.insert(pr.clone());
        }
        for (r, _) in &owned_paths {
            repo_set.insert(r.clone());
        }
        let repos_vec: Vec<String> = repo_set.into_iter().collect();

        let surfaces = surfaces_values(get_val(&fm, "surfaces"));
        let checks = maps(get_val(&fm, "checks"), &["name", "run"]);
        let checks_none = match get_val(&fm, "checks") {
            Some(Value::Sequence(_)) => false,
            other => s_opt(other) == "none",
        };
        let last_check = maps(
            get_val(&fm, "last_check"),
            &["result", "at", "by", "evidence"],
        )
        .into_iter()
        .next();

        let runs_on = lst(get_val(&fm, "runs_on"));
        let depends_on = lst(get_val(&fm, "depends_on"));
        let merged_into_s = s_opt(get_val(&fm, "merged_into"));
        let projects = lst(get_val(&fm, "projects"));
        let verified_at = s_opt(get_val(&fm, "verified_at"));
        let verified_commit = s_opt(get_val(&fm, "verified_commit"));

        let node = GraphNode {
            id: fid.clone(),
            kind: "feature".to_string(),
            node_type: "feature".to_string(),
            name,
            desc,
            area: Some(area),
            status: Some(status),
            health: Some(health),
            owner: Some(owner),
            primary_repo,
            repos: (!repos_vec.is_empty()).then_some(repos_vec),
            repo: None,
            repo_name: None,
            github: None,
            verified_at: (!verified_at.is_empty()).then_some(verified_at),
            verified_commit: (!verified_commit.is_empty()).then_some(verified_commit),
            paths: (!owned_paths.is_empty()).then(|| pairs_to_maps(&owned_paths)),
            shared_paths: (!shared_paths.is_empty()).then(|| pairs_to_maps(&shared_paths)),
            surfaces: (!surfaces.is_empty()).then_some(surfaces),
            checks: (!checks.is_empty()).then_some(checks),
            checks_none: checks_none.then_some(true),
            last_check,
            depends_on: (!depends_on.is_empty()).then(|| depends_on.clone()),
            runs_on: (!runs_on.is_empty()).then(|| runs_on.clone()),
            merged_into: (!merged_into_s.is_empty()).then_some(merged_into_s),
            projects: (!projects.is_empty()).then_some(projects),
            runtime: None,
            health_check: None,
            deploys_from: None,
            public_hosts: None,
            record: Some(rel_slash(&path, &ws.root)),
            files: lst(get_val(&fm, "files")),
            aliases: lst(get_val(&fm, "aliases")),
        };

        features.insert(
            fid,
            FeatMeta {
                node,
                runs_on,
                depends_on,
                owned_paths,
                shared_paths,
            },
        );
    }

    // 2. Optional resources (<map_dir>/resources/*.yaml)
    struct ResMeta {
        node: GraphNode,
        depends_on: Vec<String>,
        used_by: Vec<String>,
        repo: Option<String>,
        deploys_from_repo: Option<String>,
    }
    let mut resources: BTreeMap<String, ResMeta> = BTreeMap::new();
    if ws.resources_dir.is_dir() {
        let mut yaml_files: Vec<PathBuf> = fs::read_dir(&ws.resources_dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                matches!(
                    p.extension().and_then(|s| s.to_str()),
                    Some("yaml") | Some("yml")
                )
            })
            .collect();
        yaml_files.sort();
        for path in yaml_files {
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let val: Value = match serde_yaml::from_str(&text) {
                Ok(v) => v,
                Err(e) => {
                    let first = e.to_string().lines().next().unwrap_or("").to_string();
                    problems.push(format!(
                        "unreadable YAML: {} ({first})",
                        rel_slash(&path, &ws.root)
                    ));
                    continue;
                }
            };
            let Value::Mapping(r) = val else { continue };
            let file_stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let rid_raw = s_opt(r.get(Value::String("id".into())));
            let rid = if rid_raw.is_empty() {
                file_stem
            } else {
                rid_raw
            };
            if resources.contains_key(&rid) || features.contains_key(&rid) {
                problems.push(format!("duplicate id: {}", rid));
                continue;
            }
            let rkind = {
                let k = s_opt(
                    r.get(Value::String("kind".into()))
                        .or_else(|| r.get(Value::String("type".into()))),
                );
                if k.is_empty() {
                    "service".to_string()
                } else {
                    k
                }
            };
            let name_raw = s_opt(r.get(Value::String("name".into())));
            let name = if name_raw.is_empty() {
                rid.clone()
            } else {
                name_raw
            };
            let desc = s_opt(
                r.get(Value::String("desc".into()))
                    .or_else(|| r.get(Value::String("purpose".into()))),
            )
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
            let status_raw = s_opt(r.get(Value::String("status".into())));
            let status = if status_raw.is_empty() {
                "active".to_string()
            } else {
                status_raw
            };
            let owner_raw = s_opt(r.get(Value::String("owner".into())));
            let repo_raw = s_opt(r.get(Value::String("repo".into()))).to_ascii_lowercase();
            let repo = (!repo_raw.is_empty()).then_some(repo_raw);
            let mut deps = lst(r.get(Value::String("depends_on".into())));
            if deps.is_empty() {
                deps = lst(r.get(Value::String("dependencies".into())));
            }
            let used_by = lst(r.get(Value::String("used_by".into())));
            let runtime = s_opt(r.get(Value::String("runtime".into())));
            let health_check = s_opt(r.get(Value::String("health_check".into())));
            let verified_at = s_opt(r.get(Value::String("verified_at".into())));
            let public_hosts = lst(r.get(Value::String("public_hosts".into())));
            let deploys_from = match r.get(Value::String("deploys_from".into())) {
                Some(Value::Mapping(m)) => {
                    let mut row = BTreeMap::new();
                    for k in ["repo", "workflow", "trigger"] {
                        let val = s_opt(m.get(Value::String(k.to_string())));
                        if !val.is_empty() {
                            row.insert(k.to_string(), val);
                        }
                    }
                    (!row.is_empty()).then_some(row)
                }
                Some(Value::String(s)) => {
                    let t = s.trim();
                    if t.is_empty() {
                        None
                    } else {
                        let mut row = BTreeMap::new();
                        row.insert("repo".to_string(), t.to_string());
                        Some(row)
                    }
                }
                _ => None,
            };
            let deploys_from_repo = deploys_from
                .as_ref()
                .and_then(|m| m.get("repo"))
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty());

            let node = GraphNode {
                id: rid.clone(),
                kind: "resource".to_string(),
                node_type: rkind,
                name,
                desc,
                area: None,
                status: Some(status),
                health: None,
                owner: (!owner_raw.is_empty()).then_some(owner_raw),
                primary_repo: None,
                repos: None,
                repo: repo.clone(),
                repo_name: None,
                github: None,
                verified_at: (!verified_at.is_empty()).then_some(verified_at),
                verified_commit: None,
                paths: None,
                shared_paths: None,
                surfaces: None,
                checks: None,
                checks_none: None,
                last_check: None,
                depends_on: (!deps.is_empty()).then(|| deps.clone()),
                runs_on: None,
                merged_into: None,
                projects: None,
                runtime: (!runtime.is_empty()).then_some(runtime),
                health_check: (!health_check.is_empty()).then_some(health_check),
                deploys_from,
                public_hosts: (!public_hosts.is_empty()).then_some(public_hosts),
                record: Some(rel_slash(&path, &ws.root)),
                files: Vec::new(),
                aliases: lst(r.get(Value::String("aliases".into()))),
            };
            resources.insert(
                rid,
                ResMeta {
                    node,
                    depends_on: deps,
                    used_by,
                    repo,
                    deploys_from_repo,
                },
            );
        }
    }

    // 3. Nodes & repos
    let mut nodes: BTreeMap<String, GraphNode> = BTreeMap::new();
    for (fid, fm) in &features {
        nodes.insert(fid.clone(), fm.node.clone());
    }
    for (rid, rm) in &resources {
        nodes.insert(rid.clone(), rm.node.clone());
    }

    let (gh_slugs, default_org) = ws.github_slugs(None);
    let mut repo_ids: BTreeMap<String, String> = BTreeMap::new();
    let mut ensure_repo =
        |raw_name: &str, nodes: &mut BTreeMap<String, GraphNode>| -> Option<String> {
            let name = raw_name.trim().to_ascii_lowercase();
            if name.is_empty() || name == "unknown" || name == "none" {
                return None;
            }
            if let Some(existing) = repo_ids.get(&name) {
                return Some(existing.clone());
            }
            let nid = format!("repo:{name}");
            let github = ws.slug_for(&name, &gh_slugs, default_org.as_deref());
            let repo_desc = ws
                .repos
                .get(&name)
                .and_then(|rc| rc.description.clone())
                .unwrap_or_default();
            nodes.insert(
                nid.clone(),
                GraphNode {
                    id: nid.clone(),
                    kind: "repo".to_string(),
                    node_type: "repo".to_string(),
                    name: name.clone(),
                    desc: repo_desc,
                    area: None,
                    status: None,
                    health: None,
                    owner: None,
                    primary_repo: None,
                    repos: None,
                    repo: None,
                    repo_name: Some(name.clone()),
                    github,
                    verified_at: None,
                    verified_commit: None,
                    paths: None,
                    shared_paths: None,
                    surfaces: None,
                    checks: None,
                    checks_none: None,
                    last_check: None,
                    depends_on: None,
                    runs_on: None,
                    merged_into: None,
                    projects: None,
                    runtime: None,
                    health_check: None,
                    deploys_from: None,
                    public_hosts: None,
                    record: None,
                    files: Vec::new(),
                    aliases: Vec::new(),
                },
            );
            repo_ids.insert(name, nid.clone());
            Some(nid)
        };

    for repo_name in ws.repos.keys() {
        ensure_repo(repo_name, &mut nodes);
    }

    // Build path-claim lookup for shared_path edges.
    let mut claims_by_repo: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for (fid, fm) in &features {
        if fm.node.status.as_deref() == Some("retired") {
            continue;
        }
        for (repo, prefix) in &fm.owned_paths {
            claims_by_repo
                .entry(repo.clone())
                .or_default()
                .push((prefix.clone(), fid.clone()));
        }
    }

    // 4. Edges
    let mut edges: Vec<GraphEdge> = Vec::new();
    let mut dangling: Vec<(String, String, String)> = Vec::new();

    for (fid, fm) in &features {
        for target in &fm.depends_on {
            if features.contains_key(target) {
                edges.push(GraphEdge {
                    source: fid.clone(),
                    target: target.clone(),
                    kind: "depends_on".to_string(),
                });
            } else {
                dangling.push((fid.clone(), "depends_on".to_string(), target.clone()));
            }
        }
        for rid in &fm.runs_on {
            if resources.contains_key(rid) {
                edges.push(GraphEdge {
                    source: fid.clone(),
                    target: rid.clone(),
                    kind: "runs_on".to_string(),
                });
            } else {
                dangling.push((fid.clone(), "runs_on".to_string(), rid.clone()));
            }
        }
        if let Some(repos) = &fm.node.repos {
            for r in repos {
                if let Some(rnid) = ensure_repo(r, &mut nodes) {
                    edges.push(GraphEdge {
                        source: fid.clone(),
                        target: rnid,
                        kind: "in_repo".to_string(),
                    });
                }
            }
        }
        for (repo, shared_prefix) in &fm.shared_paths {
            let clean = shared_prefix.trim_end_matches('/');
            if let Some(repo_claims) = claims_by_repo.get(repo) {
                let mut best_len = 0usize;
                let mut owners: BTreeSet<String> = BTreeSet::new();
                for (prefix, owner_fid) in repo_claims {
                    if owner_fid == fid {
                        continue;
                    }
                    if prefix == shared_prefix || matches_prefix(prefix, clean) {
                        let plen = prefix.trim_end_matches('/').len();
                        if plen > best_len {
                            best_len = plen;
                            owners.clear();
                            owners.insert(owner_fid.clone());
                        } else if plen == best_len {
                            owners.insert(owner_fid.clone());
                        }
                    }
                }
                for owner_fid in owners {
                    edges.push(GraphEdge {
                        source: fid.clone(),
                        target: owner_fid,
                        kind: "shared_path".to_string(),
                    });
                }
            }
        }
    }

    for (rid, rm) in &resources {
        for dep in &rm.depends_on {
            if resources.contains_key(dep) {
                edges.push(GraphEdge {
                    source: rid.clone(),
                    target: dep.clone(),
                    kind: "dependencies".to_string(),
                });
            } else {
                dangling.push((rid.clone(), "dependencies".to_string(), dep.clone()));
            }
        }
        for consumer in &rm.used_by {
            if resources.contains_key(consumer) {
                edges.push(GraphEdge {
                    source: consumer.clone(),
                    target: rid.clone(),
                    kind: "dependencies".to_string(),
                });
            }
        }
        if let Some(ref r) = rm.deploys_from_repo {
            if let Some(rnid) = ensure_repo(r, &mut nodes) {
                edges.push(GraphEdge {
                    source: rid.clone(),
                    target: rnid,
                    kind: "deploys_from".to_string(),
                });
            }
        }
        if let Some(ref r) = rm.repo {
            if let Some(rnid) = ensure_repo(r, &mut nodes) {
                edges.push(GraphEdge {
                    source: rid.clone(),
                    target: rnid,
                    kind: "in_repo".to_string(),
                });
            }
        }
    }

    let mut seen_edges = HashSet::new();
    let mut uniq_edges = Vec::with_capacity(edges.len());
    for e in edges {
        if seen_edges.insert(e.clone()) {
            uniq_edges.push(e);
        }
    }

    // 5. Area summaries
    let mut area_map: BTreeMap<String, AreaSummary> = BTreeMap::new();
    for fm in features.values() {
        let area_name = fm
            .node
            .area
            .clone()
            .unwrap_or_else(|| "uncategorized".to_string());
        let entry = area_map.entry(area_name.clone()).or_insert_with(|| {
            let cfg = ws.areas.get(&area_name);
            AreaSummary {
                id: area_name.clone(),
                name: cfg
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| area_name.clone()),
                desc: cfg.and_then(|c| c.description.clone()),
                count: 0,
                live: 0,
                unverified: 0,
                in_build: 0,
                idea: 0,
                retired: 0,
                internal: 0,
                failing: 0,
            }
        });
        entry.count += 1;
        match fm.node.status.as_deref() {
            Some("live") => entry.live += 1,
            Some("unverified") => entry.unverified += 1,
            Some("in-build") => entry.in_build += 1,
            Some("idea") => entry.idea += 1,
            Some("retired") => entry.retired += 1,
            Some("internal") => entry.internal += 1,
            _ => {}
        }
        if fm.node.health.as_deref() == Some("fail") {
            entry.failing += 1;
        }
    }
    let areas: Vec<AreaSummary> = area_map.into_values().collect();

    let stats = GraphStats {
        features: features.len(),
        resources: resources.len(),
        repos: repo_ids.len(),
        edges: uniq_edges.len(),
        by_status,
        by_health,
    };

    LoadedGraph {
        nodes,
        edges: uniq_edges,
        areas,
        stats,
        problems,
        dangling,
    }
}
