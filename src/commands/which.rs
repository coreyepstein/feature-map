use crate::index::load_or_build_index;
use crate::workspace::{Workspace, WorkspaceArgs};
use anyhow::{bail, Result};
use clap::Args;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Args)]
pub struct WhichArgs {
    /// File path (in single-repo mode) or repository name (in multi-repo mode)
    pub target: String,

    /// File path within the repository (when the first argument is a repo name)
    pub path: Option<String>,

    /// Explicit path to index.json
    #[arg(long)]
    pub index: Option<PathBuf>,

    /// Emit JSON output
    #[arg(long)]
    pub json: bool,

    #[command(flatten)]
    pub workspace: WorkspaceArgs,
}

#[derive(Debug, Clone, Serialize)]
pub struct FeatureHitInfo {
    pub id: String,
    pub status: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merged_into: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub holds_retired: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WhichResult {
    pub repo: String,
    pub path: String,
    pub prefix: Option<String>,
    pub owners: Vec<FeatureHitInfo>,
    pub also_used_by: Vec<FeatureHitInfo>,
}

/// Prefix matching rule: a prefix ending in `/` claims every path under it and
/// the folder itself (`foo/` claims `foo`); any other prefix claims that exact
/// path or anything below it. Paths stay case-sensitive.
pub fn matches_prefix(prefix: &str, path: &str) -> bool {
    match prefix.strip_suffix('/') {
        Some(folder) => path.starts_with(prefix) || path == folder,
        None => {
            path == prefix
                || path
                    .strip_prefix(prefix)
                    .is_some_and(|rest| rest.starts_with('/'))
        }
    }
}

pub fn strip_leading_dot_slash(path: &str) -> &str {
    let mut path = path.trim_start_matches('/');
    while let Some(rest) = path.strip_prefix("./") {
        path = rest.trim_start_matches('/');
    }
    path
}

fn has_ids(ids: &Value) -> bool {
    ids.as_array().is_some_and(|a| {
        a.iter()
            .any(|x| x.as_str().is_some_and(|s| !s.trim().is_empty()))
    })
}

pub fn repo_prefixes<'a>(section: Option<&'a Value>, repo: &str) -> Vec<(&'a String, &'a Value)> {
    let Some(repos) = section.and_then(|s| s.as_object()) else {
        return Vec::new();
    };
    let want = repo.to_ascii_lowercase();
    let mut chosen: Option<&serde_json::Map<String, Value>> = None;
    for (key, entries) in repos {
        if key.to_ascii_lowercase() != want {
            continue;
        }
        if let Some(obj) = entries.as_object() {
            let has_rows = obj.iter().any(|(p, ids)| !p.is_empty() && has_ids(ids));
            if has_rows {
                chosen = Some(obj);
            }
        }
    }
    chosen
        .map(|obj| {
            obj.iter()
                .filter(|(p, ids)| !p.is_empty() && has_ids(ids))
                .collect()
        })
        .unwrap_or_default()
}

pub fn lookup(index: &Value, repo: &str, path: &str) -> (Option<String>, Vec<String>) {
    let clean = strip_leading_dot_slash(path);
    let prefixes = repo_prefixes(index.get("features").and_then(|f| f.get("paths")), repo);
    if prefixes.is_empty() {
        return (None, Vec::new());
    }

    let mut best: Option<&String> = None;
    let mut best_ids: Option<&Value> = None;
    for (pref, ids) in &prefixes {
        if matches_prefix(pref, clean) {
            let key = (pref.trim_end_matches('/').len(), pref.as_str());
            let better = match best {
                None => true,
                Some(b) => key > (b.trim_end_matches('/').len(), b.as_str()),
            };
            if better {
                best = Some(pref);
                best_ids = Some(ids);
            }
        }
    }

    let Some(best_pref) = best else {
        return (None, Vec::new());
    };
    let mut ids: Vec<String> = best_ids
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    ids.sort();
    (Some(best_pref.clone()), ids)
}

pub fn also_used_by(index: &Value, repo: &str, path: &str, owners: &[String]) -> Vec<String> {
    let clean = strip_leading_dot_slash(path);
    let shared = repo_prefixes(index.get("features").and_then(|f| f.get("shared")), repo);
    let owner_set: BTreeSet<&str> = owners.iter().map(|s| s.as_str()).collect();
    let mut ids: BTreeSet<String> = BTreeSet::new();
    for (pref, arr_val) in shared {
        if matches_prefix(pref, clean) {
            if let Some(arr) = arr_val.as_array() {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        if !owner_set.contains(s) {
                            ids.insert(s.to_string());
                        }
                    }
                }
            }
        }
    }
    ids.into_iter().collect()
}

pub fn query_which(
    ws: &Workspace,
    repo_opt: Option<&str>,
    raw_path: &str,
    index_override: Option<&Path>,
) -> Result<WhichResult> {
    let (repo, path) = match repo_opt {
        Some(r) if !r.trim().is_empty() => (r.trim().to_ascii_lowercase(), raw_path.to_string()),
        _ => {
            if let Some((r, p)) = raw_path.split_once(':') {
                if !r.contains('/') && !r.contains('\\') && !r.is_empty() && !p.is_empty() {
                    (r.trim().to_ascii_lowercase(), p.trim().to_string())
                } else if let Some((rr, rel)) = ws.resolve_file_to_repo(Path::new(raw_path)) {
                    (rr, rel)
                } else if let Some(def) = &ws.default_repo {
                    (def.clone(), raw_path.to_string())
                } else {
                    bail!("multi-repo workspace requires <repo> <path>");
                }
            } else if let Some((rr, rel)) = ws.resolve_file_to_repo(Path::new(raw_path)) {
                (rr, rel)
            } else if let Some(def) = &ws.default_repo {
                (def.clone(), raw_path.to_string())
            } else {
                bail!("multi-repo workspace requires <repo> <path>");
            }
        }
    };

    let index: Value = match index_override {
        Some(p) => serde_json::from_str(&fs::read_to_string(p)?)?,
        None => load_or_build_index(ws)?,
    };

    let (prefix, ids) = lookup(&index, &repo, &path);
    let users = also_used_by(&index, &repo, &path, &ids);
    let by_id = index
        .get("features")
        .and_then(|f| f.get("by_id"))
        .and_then(|b| b.as_object());

    let make_info = |fid: &str, with_retired: bool| -> FeatureHitInfo {
        let entry = by_id.and_then(|b| b.get(fid));
        let status = entry
            .and_then(|e| e.get("status"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let name = entry
            .and_then(|e| e.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let merged_into = entry
            .and_then(|e| e.get("merged_into"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let holds_retired = if with_retired {
            let mut olds: Vec<String> = by_id
                .into_iter()
                .flat_map(|m| m.iter())
                .filter(|(_, v)| v.get("merged_into").and_then(Value::as_str) == Some(fid))
                .map(|(k, _)| k.clone())
                .collect();
            olds.sort();
            olds
        } else {
            Vec::new()
        };
        FeatureHitInfo {
            id: fid.to_string(),
            status,
            name,
            merged_into,
            holds_retired,
        }
    };

    let owners = ids.iter().map(|fid| make_info(fid, true)).collect();
    let also = users.iter().map(|fid| make_info(fid, false)).collect();

    Ok(WhichResult {
        repo,
        path,
        prefix,
        owners,
        also_used_by: also,
    })
}

pub fn run(args: WhichArgs) -> Result<i32> {
    let ws = args.workspace.resolve()?;
    let (repo_opt, path_arg) = match args.path {
        Some(p) => (Some(args.target.as_str()), p),
        None => (None, args.target),
    };
    let res = query_which(&ws, repo_opt, &path_arg, args.index.as_deref())?;

    if args.json {
        println!("{}", serde_json::to_string_pretty(&res)?);
        return Ok(if res.owners.is_empty() && res.also_used_by.is_empty() {
            1
        } else {
            0
        });
    }

    if res.owners.is_empty() && res.also_used_by.is_empty() {
        println!("no feature claims {}:{}", res.repo, res.path);
        return Ok(1);
    }

    if !res.owners.is_empty() {
        println!(
            "prefix {}:{}",
            res.repo,
            res.prefix.as_deref().unwrap_or("")
        );
        for o in &res.owners {
            println!("owner\t{}\t{}\t{}", o.id, o.status, o.name);
            if let Some(ref target) = o.merged_into {
                println!("merged into\t{}", target);
            }
            for old in &o.holds_retired {
                println!("holds retired\t{} (merged into {})", old, o.id);
            }
        }
    } else {
        println!("no owner for {}:{}", res.repo, res.path);
    }

    for u in &res.also_used_by {
        println!("also used by\t{}\t{}\t{}", u.id, u.status, u.name);
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn folder_prefix_claims_the_folder_itself() {
        assert!(matches_prefix("src/hooks/", "src/hooks"));
        assert!(matches_prefix("src/hooks/", "src/hooks/a.sh"));
        assert!(!matches_prefix("src/hooks/", "src/hooksx"));
        assert!(matches_prefix("lib/thing", "lib/thing"));
        assert!(matches_prefix("lib/thing", "lib/thing/x.rs"));
        assert!(!matches_prefix("lib/thing", "lib/things.rs"));
        assert!(!matches_prefix("src/", "Src/a.ts"));
    }

    #[test]
    fn lookup_picks_longest_prefix_and_case_insensitive_repo() {
        let index = json!({"features": {
            "paths": {"Web-App": {"src/auth/": ["auth.login"], "src/": ["core.app"], "": ["bad"]}},
            "shared": {"web-app": {"src/auth/": ["billing.checkout", "auth.login"]}}
        }});
        let (p, ids) = lookup(&index, "web-app", "/src/auth");
        assert_eq!(p.as_deref(), Some("src/auth/"));
        assert_eq!(ids, vec!["auth.login"]);
        assert_eq!(
            also_used_by(&index, "WEB-APP", "src/auth", &["auth.login".to_string()]),
            vec!["billing.checkout"]
        );
    }
}
