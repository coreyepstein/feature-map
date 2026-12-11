use crate::records::{
    body_after_frontmatter, extract_path_entries, get_str, get_val, load_record, record_paths,
};
use crate::workspace::{rel_slash, Workspace, WorkspaceArgs};
use anyhow::{bail, Result};
use clap::Args;
use serde::Serialize;
use serde_yaml::Value;

#[derive(Debug, Args)]
pub struct SearchArgs {
    /// Query words, feature id, command, or path snippet
    pub query: Vec<String>,

    #[command(flatten)]
    pub workspace: WorkspaceArgs,

    /// Filter by area (e.g. auth, billing)
    #[arg(long)]
    pub area: Option<String>,

    /// Filter by status (idea, in-build, live, unverified, retired, internal)
    #[arg(long)]
    pub status: Option<String>,

    /// Maximum results to return
    #[arg(long, default_value_t = 10)]
    pub limit: usize,

    /// Hide retired records
    #[arg(long)]
    pub exclude_retired: bool,

    /// Print one JSON object
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub id: String,
    pub name: String,
    pub area: String,
    pub status: String,
    pub merged_into: Option<String>,
    pub score: u32,
    pub matched_in: Vec<&'static str>,
    pub summary: String,
    pub record: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchOutput {
    pub query: String,
    pub records_scanned: usize,
    pub total_hits: usize,
    pub hits: Vec<SearchHit>,
}

fn tokenize(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in s
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '/' && c != '-' && c != '_')
    {
        let t = raw.trim().to_ascii_lowercase();
        if t.len() >= 2 {
            out.push(t.clone());
            for sub in t.split(['.', '/', '-', '_']) {
                if sub.len() >= 2 && sub != t {
                    out.push(sub.to_string());
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn first_sentence(body: &str) -> String {
    for line in body.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        return t.to_string();
    }
    String::new()
}

fn collect_list(fm: &serde_yaml::Mapping, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(Value::Sequence(seq)) = get_val(fm, key) {
        for item in seq {
            match item {
                Value::String(s) => out.push(s.clone()),
                Value::Mapping(m) => {
                    if let Some(n) = get_str(m, "name") {
                        out.push(n.to_string());
                    }
                    if let (Some(r), Some(p)) = (get_str(m, "repo"), get_str(m, "prefix")) {
                        out.push(format!("{r}:{p}"));
                    } else if let Some(p) = get_str(m, "prefix") {
                        out.push(p.to_string());
                    }
                }
                _ => {}
            }
        }
    }
    out
}

pub fn execute_search(
    ws: &Workspace,
    raw_query: &str,
    area: Option<&str>,
    status: Option<&str>,
    limit: usize,
    exclude_retired: bool,
) -> Result<SearchOutput> {
    let raw_query = raw_query.trim().to_string();
    if raw_query.is_empty() {
        bail!("provide a non-empty search query");
    }
    let query_lower = raw_query.to_ascii_lowercase();
    let raw_words: Vec<String> = raw_query
        .split_whitespace()
        .map(|w| w.trim().to_ascii_lowercase())
        .filter(|w| !w.is_empty())
        .collect();
    let tokens = tokenize(&raw_query);
    if tokens.is_empty() && raw_words.is_empty() {
        bail!("query has no searchable tokens");
    }

    let area_filter = area.map(|s| s.trim().to_ascii_lowercase());
    let status_filter = status.map(|s| s.trim().to_ascii_lowercase());
    let files = record_paths(&ws.features_dir);
    let total_records = files.len();
    let mut hits: Vec<SearchHit> = Vec::new();

    for path in files {
        let Ok((fm, text)) = load_record(&path) else {
            continue;
        };
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let id = get_str(&fm, "id").unwrap_or(&stem).trim().to_string();
        let area_val = get_str(&fm, "area").unwrap_or("").trim().to_string();
        let status_val = get_str(&fm, "status").unwrap_or("").trim().to_string();
        if exclude_retired && status_val == "retired" {
            continue;
        }
        if let Some(af) = &area_filter {
            if area_val.to_ascii_lowercase() != *af {
                continue;
            }
        }
        if let Some(sf) = &status_filter {
            if status_val.to_ascii_lowercase() != *sf {
                continue;
            }
        }
        let name = get_str(&fm, "name").unwrap_or("").trim().to_string();
        let merged_into = get_str(&fm, "merged_into")
            .or_else(|| get_str(&fm, "superseded_by"))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let body = body_after_frontmatter(&text).trim();
        let summary = first_sentence(body);

        let id_l = id.to_ascii_lowercase();
        let name_l = name.to_ascii_lowercase();
        let summary_l = summary.to_ascii_lowercase();
        let body_l = body.to_ascii_lowercase();
        let aliases_l = collect_list(&fm, "aliases").join(" ").to_ascii_lowercase();
        let surfaces_l = collect_list(&fm, "surfaces").join(" ").to_ascii_lowercase();
        let repos_l = collect_list(&fm, "repos").join(" ").to_ascii_lowercase();
        let mut all_paths: Vec<String> =
            extract_path_entries(&fm, "paths", ws.default_repo.as_deref())
                .into_iter()
                .map(|(r, p)| format!("{r}:{p}"))
                .collect();
        all_paths.extend(
            extract_path_entries(&fm, "shared_paths", ws.default_repo.as_deref())
                .into_iter()
                .map(|(r, p)| format!("{r}:{p}")),
        );
        all_paths.extend(collect_list(&fm, "files"));
        let paths_l = all_paths.join(" ").to_ascii_lowercase();

        let mut score: u32 = 0;
        let mut matched_in: Vec<&'static str> = Vec::new();
        let mut mark = |field: &'static str| {
            if !matched_in.contains(&field) {
                matched_in.push(field);
            }
        };

        if id_l == query_lower {
            score += 240;
            mark("id");
        } else if id_l.contains(&query_lower) {
            score += 130;
            mark("id");
        }
        if name_l.contains(&query_lower) {
            score += 90;
            mark("name");
        }
        if !aliases_l.is_empty() && aliases_l.contains(&query_lower) {
            score += 110;
            mark("aliases");
        }
        if !paths_l.is_empty() && paths_l.contains(&query_lower) {
            score += 100;
            mark("paths");
        }
        if !surfaces_l.is_empty() && surfaces_l.contains(&query_lower) {
            score += 70;
            mark("surfaces");
        }
        if summary_l.contains(&query_lower) {
            score += 55;
            mark("summary");
        }

        let mut matched_words = 0usize;
        for w in &raw_words {
            let mut hit_word = false;
            if id_l.contains(w.as_str()) {
                score += 45;
                mark("id");
                hit_word = true;
            }
            if paths_l.contains(w.as_str()) {
                score += 36;
                mark("paths");
                hit_word = true;
            }
            if name_l.contains(w.as_str()) {
                score += 34;
                mark("name");
                hit_word = true;
            }
            if surfaces_l.contains(w.as_str()) {
                score += 26;
                mark("surfaces");
                hit_word = true;
            }
            if aliases_l.contains(w.as_str()) {
                score += 24;
                mark("aliases");
                hit_word = true;
            }
            if repos_l.contains(w.as_str()) {
                score += 18;
                mark("repos");
                hit_word = true;
            }
            if summary_l.contains(w.as_str()) {
                score += 18;
                mark("summary");
                hit_word = true;
            }
            if body_l.contains(w.as_str()) {
                score += 5;
                mark("body");
                hit_word = true;
            }
            if hit_word {
                matched_words += 1;
            }
        }
        for tok in &tokens {
            if raw_words.contains(tok) {
                continue;
            }
            if id_l.contains(tok.as_str()) {
                score += 14;
                mark("id");
            }
            if paths_l.contains(tok.as_str()) {
                score += 12;
                mark("paths");
            }
            if name_l.contains(tok.as_str()) {
                score += 10;
                mark("name");
            }
            if summary_l.contains(tok.as_str()) {
                score += 6;
                mark("summary");
            }
            if body_l.contains(tok.as_str()) {
                score += 2;
                mark("body");
            }
        }
        if raw_words.len() > 1 && matched_words == raw_words.len() {
            score += 40;
        }
        if score == 0 {
            continue;
        }
        hits.push(SearchHit {
            score,
            id,
            name,
            area: area_val,
            status: status_val,
            merged_into,
            summary,
            record: rel_slash(&path, &ws.root),
            matched_in,
        });
    }

    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.id.cmp(&b.id)));
    let total_hits = hits.len();
    hits.truncate(limit);

    Ok(SearchOutput {
        query: raw_query,
        records_scanned: total_records,
        total_hits,
        hits,
    })
}

pub fn run(args: SearchArgs) -> Result<i32> {
    let ws = args.workspace.resolve()?;
    let raw_query = args.query.join(" ");
    let out = execute_search(
        &ws,
        &raw_query,
        args.area.as_deref(),
        args.status.as_deref(),
        args.limit,
        args.exclude_retired,
    )?;

    if args.json {
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else if out.hits.is_empty() {
        println!("no matching features for {:?}", out.query);
    } else {
        for h in &out.hits {
            let extra = match &h.merged_into {
                Some(m) => format!(" -> merged into {m}"),
                None => String::new(),
            };
            println!(
                "{} | {} | {}{} ({})",
                h.id, h.name, h.status, extra, h.record
            );
            if !h.summary.is_empty() {
                println!("  {}", h.summary);
            }
        }
    }
    Ok(0)
}
