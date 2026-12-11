//! Feature index reader, prompt-time search, and 600-byte `<feature-card>` renderer.

use crate::commands::which::matches_prefix;
use crate::ignore::{ignored_by_default, ignored_by_entry};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Maximum bytes for one rendered `<feature-card>...</feature-card>` block.
pub const CARD_MAX_BYTES: usize = 600;
const MAX_WARNED: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Feature {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub status: String,
    pub links: Vec<String>,
    pub checks: Vec<String>,
    pub record: String,
    pub merged_into: String,
    pub also_used_by: Vec<(String, String, Vec<String>)>,
    pub owner: String,
    pub last_check: String,
    pub surfaces: Vec<String>,
}

type Prefixes = BTreeMap<String, Vec<(String, Vec<String>)>>;

#[derive(Clone, Debug, Default)]
pub struct Features {
    paths: Prefixes,
    shared: Prefixes,
    pub by_id: BTreeMap<String, Feature>,
    ignore: Vec<String>,
}

fn clean(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_owned()
}

fn text_of(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).map(clean).unwrap_or_default()
}

fn list_of(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(clean)
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn prefixes(value: Option<&Value>) -> Prefixes {
    let mut out = Prefixes::new();
    let Some(repos) = value.and_then(Value::as_object) else {
        return out;
    };
    for (repo, entries) in repos {
        let Some(entries) = entries.as_object() else {
            continue;
        };
        let rows = entries
            .iter()
            .filter(|(prefix, _)| !prefix.is_empty())
            .map(|(prefix, ids)| (prefix.clone(), list_of(Some(ids))))
            .filter(|(_, ids)| !ids.is_empty())
            .collect::<Vec<_>>();
        if !rows.is_empty() {
            out.insert(repo.to_ascii_lowercase(), rows);
        }
    }
    out
}

impl Features {
    pub fn parse(doc: &Value) -> Option<Self> {
        let section = doc.get("features")?.as_object()?;
        let mut by_id = BTreeMap::new();
        for (id, entry) in section.get("by_id")?.as_object()? {
            let id = clean(id);
            let record = text_of(entry.get("record"));
            if id.is_empty() || record.is_empty() {
                continue;
            }
            let merged = entry
                .get("merged_into")
                .or_else(|| entry.get("superseded_by"));
            let merged_into = match merged {
                Some(Value::Array(_)) => list_of(merged).join(", "),
                other => text_of(other),
            };
            let also_used_by = entry
                .get("also_used_by")
                .and_then(Value::as_array)
                .map(|rows| {
                    rows.iter()
                        .map(|row| {
                            (
                                text_of(row.get("repo")).to_ascii_lowercase(),
                                text_of(row.get("prefix")),
                                list_of(row.get("ids")),
                            )
                        })
                        .filter(|(repo, prefix, ids)| {
                            !repo.is_empty() && !prefix.is_empty() && !ids.is_empty()
                        })
                        .collect()
                })
                .unwrap_or_default();
            let owner = text_of(entry.get("owner"));
            let owner = if owner.eq_ignore_ascii_case("unknown") {
                String::new()
            } else {
                owner
            };
            let last_check = match text_of(entry.get("last_check")).as_str() {
                "pass" => "pass".to_owned(),
                "fail" => "fail".to_owned(),
                _ => String::new(),
            };
            let surfaces = list_of(entry.get("surfaces"));
            by_id.insert(
                id.clone(),
                Feature {
                    id,
                    name: text_of(entry.get("name")),
                    desc: text_of(entry.get("desc")),
                    status: text_of(entry.get("status")),
                    links: list_of(entry.get("links")),
                    checks: list_of(entry.get("checks")),
                    record,
                    merged_into,
                    also_used_by,
                    owner,
                    last_check,
                    surfaces,
                },
            );
        }
        let paths = prefixes(section.get("paths"));
        if by_id.is_empty() {
            return None;
        }
        Some(Self {
            paths,
            shared: prefixes(section.get("shared")),
            by_id,
            ignore: list_of(section.get("ignore")),
        })
    }

    /// Fast in-memory prompt-time search (`score >= 12` with `>= 2` distinct hits,
    /// or exact `area.feature` id).
    pub fn search_prompt(&self, prompt: &str, limit: usize) -> Vec<Feature> {
        if limit == 0 || prompt.trim().len() < 12 {
            return Vec::new();
        }
        let mut cut = prompt.len().min(2048);
        while !prompt.is_char_boundary(cut) {
            cut -= 1;
        }
        let lower = prompt[..cut].to_ascii_lowercase();
        let tokens = prompt_tokens(&lower);
        if tokens.is_empty() {
            return Vec::new();
        }
        let mut scored: Vec<(u32, &Feature)> = Vec::new();
        for feature in self.by_id.values() {
            let id_lower = feature.id.to_ascii_lowercase();
            let exact_id = contains_id_token(&lower, &id_lower);
            if feature.status == "retired" && !exact_id {
                continue;
            }
            let mut score = 0u32;
            let mut distinct_hits = 0usize;
            if exact_id {
                score += 30;
                distinct_hits += 2;
            }
            let name_lower = feature.name.to_ascii_lowercase();
            let desc_lower = feature.desc.to_ascii_lowercase();
            let surfaces_lower: Vec<String> = feature
                .surfaces
                .iter()
                .map(|s| s.to_ascii_lowercase())
                .collect();
            let id_parts: Vec<&str> = id_lower
                .split(['.', '-', '_'])
                .filter(|p| p.len() >= 3)
                .collect();

            for surf in &surfaces_lower {
                if surf.len() >= 8 && surf.contains(' ') && lower.contains(surf.as_str()) {
                    score += 14;
                    distinct_hits += 2;
                    break;
                }
            }
            for tok in &tokens {
                let mut hit = false;
                if id_parts.contains(&tok.as_str()) {
                    score += 6;
                    hit = true;
                }
                if contains_word(&name_lower, tok) {
                    score += 5;
                    hit = true;
                }
                if surfaces_lower.iter().any(|s| contains_word(s, tok)) {
                    score += 4;
                    hit = true;
                } else if contains_word(&desc_lower, tok) {
                    score += 2;
                    hit = true;
                }
                if hit {
                    distinct_hits += 1;
                }
            }
            if exact_id || (distinct_hits >= 2 && score >= 12) {
                scored.push((score, feature));
            }
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
        scored
            .into_iter()
            .take(limit)
            .map(|(_, f)| f.clone())
            .collect()
    }

    pub fn maps(&self, repo: &str) -> bool {
        self.paths.contains_key(&repo.to_ascii_lowercase())
    }

    pub fn feature(&self, id: &str) -> Option<&Feature> {
        self.by_id.get(id)
    }

    pub fn owners(&self, repo: &str, path: &str) -> Option<(&str, &[String])> {
        let key = repo.to_ascii_lowercase();
        self.paths
            .get(&key)?
            .iter()
            .filter(|(prefix, _)| matches_prefix(prefix, path))
            .max_by(|a, b| {
                (a.0.trim_end_matches('/').len(), &a.0)
                    .cmp(&(b.0.trim_end_matches('/').len(), &b.0))
            })
            .map(|(prefix, ids)| (prefix.as_str(), ids.as_slice()))
    }

    pub fn also_used_by(&self, repo: &str, path: &str, owners: &[String]) -> Vec<String> {
        let key = repo.to_ascii_lowercase();
        let mut ids = BTreeSet::new();
        for (prefix, users) in self.shared.get(&key).into_iter().flatten() {
            if matches_prefix(prefix, path) {
                ids.extend(users.iter().cloned());
            }
        }
        for owner in owners.iter().filter_map(|id| self.by_id.get(id)) {
            for (shared_repo, prefix, users) in &owner.also_used_by {
                if shared_repo == &key && matches_prefix(prefix, path) {
                    ids.extend(users.iter().cloned());
                }
            }
        }
        ids.into_iter().filter(|id| !owners.contains(id)).collect()
    }

    pub fn ignored(&self, repo: &str, path: &str) -> bool {
        ignored_by_default(path)
            || self
                .ignore
                .iter()
                .any(|entry| ignored_by_entry(entry, repo, path))
    }

    pub fn records_dir(&self) -> String {
        let mut common: Option<Vec<&str>> = None;
        for feature in self.by_id.values() {
            let mut parts = feature.record.split('/').collect::<Vec<_>>();
            parts.pop();
            common = Some(match common {
                None => parts,
                Some(have) => have
                    .iter()
                    .zip(&parts)
                    .take_while(|(a, b)| a == b)
                    .map(|(a, _)| *a)
                    .collect(),
            });
        }
        let dir = common.unwrap_or_default().join("/");
        if dir.is_empty() {
            ".feature-map/features".to_string()
        } else {
            dir
        }
    }
}

const PROMPT_STOPWORDS: &[&str] = &[
    "about", "after", "again", "also", "been", "before", "being", "build", "check", "could",
    "create", "does", "done", "each", "file", "files", "find", "from", "have", "help", "here",
    "into", "just", "keep", "know", "like", "line", "list", "look", "make", "more", "move", "need",
    "next", "only", "open", "other", "over", "please", "read", "really", "same", "send", "ship",
    "should", "show", "some", "still", "sure", "take", "tell", "that", "them", "then", "there",
    "these", "they", "thing", "things", "this", "time", "today", "update", "using", "want", "well",
    "were", "what", "when", "where", "which", "while", "will", "with", "work", "working", "would",
    "your",
];

fn prompt_tokens(lower: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in lower.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')) {
        let tok = raw.trim_matches(|c| c == '-' || c == '_');
        if tok.len() < 3 || PROMPT_STOPWORDS.contains(&tok) {
            continue;
        }
        if tok.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if !out.iter().any(|s| s == tok) {
            out.push(tok.to_owned());
            if out.len() >= 48 {
                break;
            }
        }
    }
    out
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    if haystack.is_empty() || needle.is_empty() {
        return false;
    }
    let bytes = haystack.as_bytes();
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(needle) {
        let idx = start + rel;
        let end = idx + needle.len();
        let left_ok = idx == 0 || !bytes[idx - 1].is_ascii_alphanumeric();
        let right_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
        if left_ok && right_ok {
            return true;
        }
        start = idx + 1;
    }
    false
}

fn contains_id_token(lower: &str, id_lower: &str) -> bool {
    id_lower.contains('.') && contains_word(lower, id_lower)
}

pub fn clip(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let mut cut = max.saturating_sub(3);
    while cut > 0 && !text.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}...", &text[..cut])
}

fn capped(ids: &[String], most: usize) -> String {
    let mut out = ids
        .iter()
        .take(most)
        .map(|id| clip(id, 60))
        .collect::<Vec<_>>()
        .join(", ");
    if ids.len() > most {
        out.push_str(&format!(", +{} more", ids.len() - most));
    }
    out
}

const CARD_OPEN: &str = "<feature-card>\n";
const CARD_CLOSE: &str = "</feature-card>\n";

/// Render a `<feature-card>` guaranteed to fit within `CARD_MAX_BYTES` (600 bytes)
/// using progressive truncation across description, checks, links, and shared users.
pub fn card(feature: &Feature, also_used_by: &[String]) -> Option<String> {
    let status = if feature.status.is_empty() {
        "no status"
    } else {
        &feature.status
    };
    let head = if feature.owner.is_empty() {
        format!(
            "Feature `{}` ({}): {}\n",
            clip(&feature.id, 80),
            clip(status, 20),
            clip(&feature.name, 100)
        )
    } else {
        format!(
            "Feature `{}` ({}, owner: {}): {}\n",
            clip(&feature.id, 80),
            clip(status, 20),
            clip(&feature.owner, 32),
            clip(&feature.name, 100)
        )
    };
    let check_badge = if feature.last_check == "fail" {
        " [LAST CHECK: FAIL]"
    } else {
        ""
    };
    let retired = match (feature.status == "retired", feature.merged_into.is_empty()) {
        (false, _) => String::new(),
        (true, true) => "This feature is retired.\n".to_owned(),
        (true, false) => format!(
            "This feature is retired. It was merged into {}.\n",
            clip(&feature.merged_into, 80)
        ),
    };
    let keep = format!(
        "Keep this record correct if you change what it describes: {}\n",
        feature.record
    );
    let check = |max: usize| match feature.checks.split_first() {
        None => "Check to run: no check\n".to_owned(),
        Some((first, [])) => format!("Check to run: {}{check_badge}\n", clip(first, max)),
        Some((first, rest)) => format!(
            "Check to run: {} (+{} more){check_badge}\n",
            clip(first, max),
            rest.len()
        ),
    };
    let links = |most: usize| {
        if feature.links.is_empty() || most == 0 {
            String::new()
        } else {
            format!("Linked features: {}\n", capped(&feature.links, most))
        }
    };
    let also = |most: usize| {
        if also_used_by.is_empty() || most == 0 {
            String::new()
        } else {
            format!("Also used by: {}\n", capped(also_used_by, most))
        }
    };

    for (check_max, links_most, also_most, desc_min) in [
        (110, 4, 4, 120),
        (90, 3, 3, 60),
        (60, 2, 2, 0),
        (40, 0, 0, 0),
    ] {
        let (check, links, also) = (check(check_max), links(links_most), also(also_most));
        let fixed = CARD_OPEN.len()
            + head.len()
            + retired.len()
            + links.len()
            + check.len()
            + also.len()
            + keep.len()
            + CARD_CLOSE.len();
        let Some(room) = CARD_MAX_BYTES.checked_sub(fixed) else {
            continue;
        };
        let wanted = feature.desc.len() + 1;
        if room < wanted.min(desc_min) {
            continue;
        }
        let desc = if feature.desc.is_empty() || room < 8 {
            String::new()
        } else {
            format!("{}\n", clip(&feature.desc, room - 1))
        };
        return Some(format!(
            "{CARD_OPEN}{head}{desc}{retired}{links}{check}{also}{keep}{CARD_CLOSE}"
        ));
    }
    None
}

pub fn warning(when: &str, entries: &[&crate::hook::state::Entry]) -> String {
    let mut out = format!(
        "Feature map: {when} changed code for {} feature(s) without editing the feature record. Update each record if the change altered what it describes:\n",
        entries.len()
    );
    for entry in entries.iter().take(MAX_WARNED) {
        out.push_str(&format!(
            "- `{}`: {}\n",
            clip(&entry.id, 80),
            clip(&entry.record_path, 200)
        ));
    }
    if entries.len() > MAX_WARNED {
        out.push_str(&format!("- +{} more\n", entries.len() - MAX_WARNED));
    }
    if let Some(first) = entries.first() {
        out.push_str(&format!(
            "Quick update: `feature-map annotate {} --note \"<what changed>\" --reindex`\n",
            clip(&first.id, 80),
        ));
    }
    out
}

pub fn unmapped_note(repo: &str, path: &str, records_dir: &str) -> String {
    format!(
        "Feature map: `{}:{}` is new code with no feature record. Add its path with `feature-map annotate <id> --add-path {} --reindex` or create a record under {}/\n",
        clip(repo, 80),
        clip(path, 200),
        clip(path, 120),
        clip(records_dir, 200)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn card_respects_600_byte_budget_with_progressive_truncation() {
        let feat = Feature {
            id: "billing.checkout".into(),
            name: "Hosted checkout flow".into(),
            desc: "A".repeat(500),
            status: "live".into(),
            owner: "alice".into(),
            last_check: "fail".into(),
            links: vec![
                "auth.session".into(),
                "billing.invoices".into(),
                "billing.tax".into(),
                "emails.receipts".into(),
            ],
            checks: vec!["checkout staging canary".into(), "webhook smoke".into()],
            record: ".feature-map/features/billing/billing.checkout.md".into(),
            ..Default::default()
        };
        let rendered = card(&feat, &["orders.fulfillment".into()]).unwrap();
        assert!(rendered.len() <= CARD_MAX_BYTES, "len={}", rendered.len());
        assert!(rendered.contains("owner: alice"));
        assert!(rendered.contains("[LAST CHECK: FAIL]"));
        assert!(rendered.starts_with("<feature-card>\n"));
        assert!(rendered.ends_with("</feature-card>\n"));
    }

    #[test]
    fn prompt_search_matches_exact_id_and_scored_tokens() {
        let doc = json!({
            "schema": "feature-map-index.v1",
            "features": {
                "paths": { "web": { "src/auth/": ["auth.login"] } },
                "by_id": {
                    "auth.login": {
                        "name": "User login and session",
                        "desc": "Authenticates users with OAuth and issues session cookies.",
                        "status": "live",
                        "owner": "alice",
                        "surfaces": ["POST /v1/auth/login"],
                        "record": ".feature-map/features/auth/auth.login.md"
                    }
                }
            }
        });
        let features = Features::parse(&doc).unwrap();
        assert!(features
            .search_prompt("how does the weather look today", 2)
            .is_empty());
        let hits = features.search_prompt("where do we handle login session cookies", 2);
        assert_eq!(hits.first().map(|f| f.id.as_str()), Some("auth.login"));
        let exact = features.search_prompt("please inspect auth.login", 2);
        assert_eq!(exact.first().map(|f| f.id.as_str()), Some("auth.login"));
    }
}
