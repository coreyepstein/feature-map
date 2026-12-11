use crate::index::load_or_build_index;
use crate::records::atomic_write;
use crate::workspace::WorkspaceArgs;
use anyhow::Result;
use clap::Args;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;

#[derive(Debug, Args)]
pub struct OverlapsArgs {
    #[command(flatten)]
    pub workspace: WorkspaceArgs,

    /// Emit the full overlap report as JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Serialize)]
struct IdenticalClaim {
    repo: String,
    prefix: String,
    ids: Vec<String>,
}

#[derive(Debug, Serialize)]
struct HeldEntry {
    prefix: String,
    ids: Vec<String>,
}

#[derive(Debug, Serialize)]
struct ContainsEntry {
    id: String,
    repo: String,
    prefix: String,
    holds: Vec<HeldEntry>,
}

#[derive(Debug, Serialize)]
struct BroadEntry {
    id: String,
    other_prefixes_inside: usize,
    other_records_inside: Vec<String>,
}

#[derive(Debug, Serialize)]
struct OverlapCounts {
    identical_prefix_claims: usize,
    records_in_identical_claims: usize,
    containing_prefixes: usize,
    broad_records: usize,
}

#[derive(Debug, Serialize)]
struct OverlapReport {
    counts: OverlapCounts,
    identical: Vec<IdenticalClaim>,
    broad: Vec<BroadEntry>,
    contains: Vec<ContainsEntry>,
}

fn inside(outer: &str, inner: &str) -> bool {
    if inner == outer {
        return false;
    }
    if outer.ends_with('/') {
        inner.starts_with(outer)
    } else {
        inner.starts_with(&format!("{}/", outer))
    }
}

pub fn run(args: OverlapsArgs) -> Result<i32> {
    let ws = args.workspace.resolve()?;
    let index = load_or_build_index(&ws)?;
    let repo_paths = index
        .get("features")
        .and_then(|f| f.get("paths"))
        .and_then(|p| p.as_object())
        .ok_or_else(|| anyhow::anyhow!("index missing features.paths"))?;

    let mut identical: Vec<IdenticalClaim> = Vec::new();
    let mut contains: Vec<ContainsEntry> = Vec::new();
    let mut broad_map: BTreeMap<String, (usize, BTreeSet<String>)> = BTreeMap::new();

    let mut repos: Vec<&String> = repo_paths.keys().collect();
    repos.sort();

    for repo in repos {
        let Some(prefixes_obj) = repo_paths.get(repo).and_then(|v| v.as_object()) else {
            continue;
        };
        let mut prefixes: Vec<&String> = prefixes_obj.keys().collect();
        prefixes.sort();

        for prefix in &prefixes {
            let mut ids: Vec<String> = prefixes_obj
                .get(*prefix)
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            ids.sort();

            if ids.len() > 1 {
                identical.push(IdenticalClaim {
                    repo: repo.clone(),
                    prefix: (*prefix).clone(),
                    ids: ids.clone(),
                });
            }

            let id_set: BTreeSet<&str> = ids.iter().map(|s| s.as_str()).collect();
            let mut held: Vec<HeldEntry> = Vec::new();
            for other in &prefixes {
                if inside(prefix, other) {
                    let mut others: Vec<String> = prefixes_obj
                        .get(*other)
                        .and_then(|v| v.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_str())
                                .filter(|s| !id_set.contains(s))
                                .map(str::to_string)
                                .collect::<BTreeSet<_>>()
                                .into_iter()
                                .collect()
                        })
                        .unwrap_or_default();
                    others.sort();
                    if !others.is_empty() {
                        held.push(HeldEntry {
                            prefix: (*other).clone(),
                            ids: others,
                        });
                    }
                }
            }

            if !held.is_empty() {
                for fid in &ids {
                    let entry = broad_map
                        .entry(fid.clone())
                        .or_insert_with(|| (0, BTreeSet::new()));
                    entry.0 += held.len();
                    for h in &held {
                        for hid in &h.ids {
                            entry.1.insert(hid.clone());
                        }
                    }
                    contains.push(ContainsEntry {
                        id: fid.clone(),
                        repo: repo.clone(),
                        prefix: (*prefix).clone(),
                        holds: held
                            .iter()
                            .map(|h| HeldEntry {
                                prefix: h.prefix.clone(),
                                ids: h.ids.clone(),
                            })
                            .collect(),
                    });
                }
            }
        }
    }

    contains.sort_by(|a, b| (&a.id, &a.repo, &a.prefix).cmp(&(&b.id, &b.repo, &b.prefix)));

    let mut ranked: Vec<BroadEntry> = broad_map
        .into_iter()
        .map(|(id, (prefixes, records))| BroadEntry {
            id,
            other_prefixes_inside: prefixes,
            other_records_inside: records.into_iter().collect(),
        })
        .collect();
    ranked.sort_by(|a, b| {
        b.other_records_inside
            .len()
            .cmp(&a.other_records_inside.len())
            .then_with(|| a.id.cmp(&b.id))
    });

    let records_in_identical: BTreeSet<&str> = identical
        .iter()
        .flat_map(|c| c.ids.iter().map(|s| s.as_str()))
        .collect();

    let report = OverlapReport {
        counts: OverlapCounts {
            identical_prefix_claims: identical.len(),
            records_in_identical_claims: records_in_identical.len(),
            containing_prefixes: contains.len(),
            broad_records: ranked.len(),
        },
        identical,
        broad: ranked,
        contains,
    };

    fs::create_dir_all(&ws.state_dir)?;
    let out_path = ws.state_dir.join("overlaps.json");
    atomic_write(
        &out_path,
        format!("{}\n", serde_json::to_string_pretty(&report)?).as_bytes(),
    )?;

    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!("{}", serde_json::to_string(&report.counts)?);
        let top8: Vec<String> = report
            .broad
            .iter()
            .take(8)
            .map(|b| format!("{} ({})", b.id, b.other_records_inside.len()))
            .collect();
        println!("broadest: {}", top8.join(", "));
    }
    Ok(0)
}
