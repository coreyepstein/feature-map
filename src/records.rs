use anyhow::{anyhow, bail, Result};
use regex::Regex;
use serde_yaml::Value;
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tempfile::NamedTempFile;
use url::Url;

pub const ALLOWED_STATUS: &[&str] = &[
    "idea",
    "in-build",
    "live",
    "unverified",
    "retired",
    "internal",
];

pub const LAST_CHECK_KEYS: &[&str] = &["result", "at", "by", "evidence"];

pub const SIGNED_KEYS: &[&str] = &[
    "signature",
    "sig",
    "token",
    "key",
    "accesstoken",
    "apikey",
    "auth",
    "authorization",
    "password",
    "secret",
    "credential",
    "sessiontoken",
    "jwt",
    "code",
    "se",
    "sp",
    "sv",
    "keypairid",
    "policy",
    "expires",
    "googleaccessid",
    "awsaccesskeyid",
];

pub const SIGNED_PREFIXES: &[&str] = &["xamz", "xgoog", "xoss"];

fn secret_shapes() -> &'static [Regex] {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [
            r"AKIA[0-9A-Z]{16}",
            r"ASIA[0-9A-Z]{16}",
            r"-----BEGIN [A-Z ]*PRIVATE KEY-----",
            r"\bgh[pousr]_[A-Za-z0-9]{30,}",
            r"\bgithub_pat_[A-Za-z0-9_]{30,}",
            r"\bxox[abprs]-[A-Za-z0-9-]{10,}",
            r"\bsk-[A-Za-z0-9_-]{24,}",
            r"\b[sr]k_(live|test)_[A-Za-z0-9]{16,}",
            r"\bwhsec_[A-Za-z0-9]{16,}",
            r"\bAIza[0-9A-Za-z_-]{30,}",
            r"\beyJ[A-Za-z0-9_-]{15,}\.[A-Za-z0-9_-]{15,}\.[A-Za-z0-9_-]{10,}",
            r"[a-z][a-z0-9+.-]*://[^\s/:@`]+:[^\s/@`]+@",
            r#"(?i)\b(password|passwd|secret|api[_-]?key|token)\s*[=:]\s*['"]?[A-Za-z0-9+/_-]{24,}"#,
        ]
        .iter()
        .map(|p| Regex::new(p).expect("valid secret regex"))
        .collect()
    })
}

pub fn unsafe_text_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(concat!(
            r"(AKIA[0-9A-Z]{16}|ASIA[0-9A-Z]{16}|PRIVATE KEY|\bgh[pousr]_[A-Za-z0-9]{20,}",
            r"|\bxox[abprs]-|\bsk-[A-Za-z0-9_-]{20,}|\b[sr]k_(live|test)_|\bwhsec_",
            r"|\beyJ[A-Za-z0-9_-]{15,}\.",
            r"|\b\d{1,3}(\.\d{1,3}){3}\b|\blocalhost\b|://|:\d{2,5}\b|arn:aws|amazonaws\.com",
            r"|\b[A-Z][A-Z0-9]*_[A-Z0-9_]+\s*=\s*\S)"
        ))
        .unwrap()
    })
}

pub fn id_shape() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[a-z0-9][a-z0-9-]*(\.[a-z0-9][a-z0-9-]*)+$").unwrap())
}

pub fn at_shape() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$").unwrap())
}

pub fn scheme_prefix_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)^[a-z][a-z0-9+.-]*://").unwrap())
}

pub fn by_shape_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._@-]{0,63}$").unwrap())
}

fn key_line_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_-]*:").unwrap())
}

fn status_line_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"^(status:\s*)("[^"]*"|'[^']*'|[^\s#]+)(.*)$"#).unwrap())
}

pub fn has_secret_shape(text: &str) -> bool {
    secret_shapes().iter().any(|r| r.is_match(text))
}

/// Returns `(frontmatter text, byte offset of "\n---\n")`.
pub fn split_frontmatter(text: &str) -> Result<(&str, usize)> {
    let normalized_crlf = text.starts_with("---\r\n");
    if !text.starts_with("---\n") && !normalized_crlf {
        bail!("no frontmatter");
    }
    let start = if normalized_crlf { 5 } else { 4 };
    let rest = &text[start..];
    if let Some(rel_end) = rest.find("\n---\n") {
        let end = start + rel_end;
        return Ok((&text[start..end], end));
    }
    if let Some(rel_end) = rest.find("\n---\r\n") {
        let end = start + rel_end;
        return Ok((&text[start..end], end));
    }
    if rest.ends_with("\n---") {
        let end = text.len() - 4;
        return Ok((&text[start..end], end));
    }
    bail!("no closing frontmatter delimiter")
}

pub fn body_after_frontmatter(text: &str) -> &str {
    let Ok((_, end)) = split_frontmatter(text) else {
        return text;
    };
    let tail = &text[end..];
    if let Some(rest) = tail.strip_prefix("\n---\n") {
        rest
    } else if let Some(rest) = tail.strip_prefix("\n---\r\n") {
        rest
    } else {
        tail.strip_prefix("\n---").unwrap_or_default()
    }
}

pub fn load_record(path: &Path) -> Result<(serde_yaml::Mapping, String)> {
    let text = fs::read_to_string(path)?;
    let (fm_str, _) = split_frontmatter(&text)?;
    let val: Value = serde_yaml::from_str(fm_str)?;
    let map = val
        .as_mapping()
        .ok_or_else(|| anyhow!("frontmatter is not a map"))?
        .clone();
    Ok((map, text))
}

pub fn record_paths(features_dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(areas) = fs::read_dir(features_dir) else {
        return out;
    };
    let mut area_dirs: Vec<PathBuf> = areas
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    area_dirs.sort();
    for area_dir in area_dirs {
        let Ok(entries) = fs::read_dir(&area_dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("md"))
            .collect();
        files.sort();
        out.extend(files);
    }
    out
}

pub fn get_str<'a>(map: &'a serde_yaml::Mapping, key: &str) -> Option<&'a str> {
    map.get(Value::String(key.to_string()))
        .and_then(|v| v.as_str())
}

pub fn get_val<'a>(map: &'a serde_yaml::Mapping, key: &str) -> Option<&'a Value> {
    map.get(Value::String(key.to_string()))
}

pub fn scalar_to_string(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Bool(b) => if *b { "true" } else { "false" }.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.trim().to_string(),
        _ => String::new(),
    }
}

/// Extract `(repo, prefix)` pairs from `paths:` or `shared_paths:`.
/// In single-repo mode (`default_repo = Some(r)`), entries may omit `repo:`
/// (either `{prefix: "src/foo/"}` or a bare string `"src/foo/"`).
pub fn extract_path_entries(
    fm: &serde_yaml::Mapping,
    key: &str,
    default_repo: Option<&str>,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(Value::Sequence(seq)) = get_val(fm, key) else {
        return out;
    };
    let rec_primary = get_str(fm, "primary_repo")
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let fallback_repo = default_repo.or(rec_primary);

    for item in seq {
        match item {
            Value::Mapping(m) => {
                let repo = get_str(m, "repo")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .or(fallback_repo);
                let prefix = get_str(m, "prefix")
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                if let (Some(r), Some(pr)) = (repo, prefix) {
                    out.push((r.to_ascii_lowercase(), pr.to_string()));
                }
            }
            Value::String(s) => {
                let t = s.trim();
                if !t.is_empty() {
                    if let Some(r) = fallback_repo {
                        out.push((r.to_ascii_lowercase(), t.to_string()));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

pub fn check_names(fm: &serde_yaml::Mapping) -> Vec<String> {
    let Some(Value::Sequence(seq)) = get_val(fm, "checks") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in seq {
        if let Value::Mapping(m) = item {
            if let Some(name) = get_str(m, "name") {
                out.push(name.to_string());
            }
        }
    }
    out
}

pub fn evidence_link_problem(value: &str) -> Option<&'static str> {
    if value.is_empty()
        || value.len() > 500
        || value
            .chars()
            .any(|ch| ch.is_whitespace() || (ch as u32) < 32)
    {
        return Some("evidence must be one http or https link with no spaces");
    }
    let Ok(url) = Url::parse(value) else {
        return Some("evidence is not a readable link");
    };
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Some("evidence must be an http or https link");
    }
    if !url.username().is_empty() || url.password().is_some() || url.authority().contains('@') {
        return Some("evidence link carries a user name or password");
    }
    let signed_set: HashSet<&str> = SIGNED_KEYS.iter().copied().collect();
    for part in [url.query(), url.fragment()].into_iter().flatten() {
        for (key, _) in url::form_urlencoded::parse(part.as_bytes()) {
            let k: String = key
                .to_lowercase()
                .chars()
                .filter(|&c| c != '-' && c != '_')
                .collect();
            if signed_set.contains(k.as_str()) || SIGNED_PREFIXES.iter().any(|p| k.starts_with(p)) {
                return Some("evidence link looks signed or carries a credential");
            }
        }
    }
    if has_secret_shape(value) {
        return Some("evidence link matches a secret shape");
    }
    None
}

pub fn last_check_problem(fm: &serde_yaml::Mapping) -> Option<&'static str> {
    let status = get_str(fm, "status");
    let Some(lc_val) = get_val(fm, "last_check") else {
        return if status == Some("live") {
            Some("status is live but there is no last_check")
        } else {
            None
        };
    };
    let Value::Mapping(lc) = lc_val else {
        return Some("last_check is not a map of result, at, by, evidence");
    };
    let allowed: HashSet<&str> = LAST_CHECK_KEYS.iter().copied().collect();
    for k in lc.keys() {
        let Some(ks) = k.as_str() else {
            return Some("last_check is not a map of result, at, by, evidence");
        };
        if !allowed.contains(ks) {
            return Some("last_check is not a map of result, at, by, evidence");
        }
    }
    let result = get_str(lc, "result");
    if !matches!(result, Some("pass") | Some("fail")) {
        return Some("last_check.result is not pass or fail");
    }
    let at_str = get_str(lc, "at").unwrap_or("");
    if !at_shape().is_match(at_str) {
        return Some("last_check.at is not a UTC time like 2026-12-05T14:00:00Z");
    }
    let by = get_str(lc, "by");
    if !matches!(by, Some(s) if !s.trim().is_empty() && !s.contains('\n')) {
        return Some("last_check.by is missing");
    }
    if let Some(ev_val) = get_val(lc, "evidence") {
        let Some(ev) = ev_val.as_str() else {
            return Some("last_check.evidence is not one line");
        };
        if ev.trim().is_empty() || ev.contains('\n') || ev.len() > 500 {
            return Some("last_check.evidence is not one line");
        }
        if scheme_prefix_re().is_match(ev) && evidence_link_problem(ev).is_some() {
            return Some("last_check.evidence is a link that looks signed or carries a credential");
        }
    }
    if check_names(fm).is_empty() {
        return Some("last_check on a record that lists no check");
    }
    if status == Some("live") && result != Some("pass") {
        return Some("status is live but last_check.result is not pass");
    }
    if status == Some("unverified") && result == Some("pass") {
        return Some("last_check.result is pass but status is still unverified");
    }
    None
}

pub fn find_record(
    map_dir: &Path,
    features_dir: &Path,
    is_default: bool,
    fid: &str,
) -> Result<PathBuf> {
    if !id_shape().is_match(fid) {
        bail!("refused: that is not a valid feature id (expected <area>.<name>)");
    }
    if !features_dir.is_dir() {
        bail!("refused: the features folder does not exist");
    }
    let root = fs::canonicalize(features_dir)?;
    if is_default {
        let map_real = fs::canonicalize(map_dir)?;
        if !root.starts_with(&map_real) {
            bail!("refused: the features folder resolves outside the feature map");
        }
    }
    let want_name = format!("{}.md", fid);
    let hits: Vec<PathBuf> = record_paths(features_dir)
        .into_iter()
        .filter(|p| p.file_name().and_then(|s| s.to_str()) == Some(want_name.as_str()))
        .collect();
    if hits.is_empty() {
        bail!("refused: unknown feature id {}", fid);
    }
    if hits.len() > 1 {
        bail!("refused: more than one record has the id {}", fid);
    }
    let path = &hits[0];
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        bail!(
            "refused: the record for {} is a symlink or resolves outside the features folder",
            fid
        );
    }
    let real = fs::canonicalize(path)?;
    let parent_parent = real.parent().and_then(|p| p.parent());
    if !real.starts_with(&root) || parent_parent != Some(root.as_path()) {
        bail!(
            "refused: the record for {} resolves outside the features folder",
            fid
        );
    }
    if !real.is_file() {
        bail!("refused: the record for {} is not a file", fid);
    }
    Ok(real)
}

pub fn find_block(lines: &[String], key: &str) -> Option<(usize, usize)> {
    let prefix = format!("{}:", key);
    let start = lines.iter().position(|l| l.starts_with(&prefix))?;
    let mut end = start + 1;
    while end < lines.len() && !key_line_re().is_match(&lines[end]) {
        end += 1;
    }
    while end > start + 1 && (lines[end - 1].trim().is_empty() || lines[end - 1].starts_with('#')) {
        end -= 1;
    }
    Some((start, end))
}

pub fn atomic_write(target: &Path, bytes: &[u8]) -> Result<()> {
    let folder = target
        .parent()
        .ok_or_else(|| anyhow!("target has no parent directory"))?;
    fs::create_dir_all(folder)?;
    let orig_perms = fs::metadata(target).ok().map(|m| m.permissions());
    let mut tmp = NamedTempFile::new_in(folder)?;
    tmp.write_all(bytes)?;
    if let Some(perms) = orig_perms {
        tmp.as_file().set_permissions(perms)?;
    }
    tmp.persist(target)?;
    Ok(())
}

fn new_status(status: &str, result: &str) -> String {
    if result == "pass" && status == "unverified" {
        return "live".to_string();
    }
    if result == "fail" && status == "live" {
        return "unverified".to_string();
    }
    status.to_string()
}

pub fn rewrite_record(
    text: &str,
    result: &str,
    at: &str,
    by: &str,
    evidence: Option<&str>,
) -> Result<(String, String, String)> {
    let (fm_text, end) = split_frontmatter(text)?;
    let mut lines: Vec<String> = fm_text.split('\n').map(|s| s.to_string()).collect();

    let mut fresh = vec![
        "last_check:".to_string(),
        format!("  result: {}", result),
        format!("  at: \"{}\"", at),
        format!("  by: {}", serde_json::to_string(by)?),
    ];
    if let Some(ev) = evidence {
        fresh.push(format!("  evidence: {}", serde_json::to_string(ev)?));
    }

    if let Some((s, e)) = find_block(&lines, "last_check") {
        lines.splice(s..e, fresh);
    } else if let Some((_, e)) = find_block(&lines, "checks") {
        lines.splice(e..e, fresh);
    } else {
        bail!("refused: the record's frontmatter has no checks block");
    }

    let fm_val: Value = serde_yaml::from_str(fm_text)?;
    let fm = fm_val
        .as_mapping()
        .ok_or_else(|| anyhow!("frontmatter is not a map"))?;
    let before = get_str(fm, "status").unwrap_or("").to_string();
    let after = new_status(&before, result);

    if after != before {
        let idx = lines
            .iter()
            .position(|l| l.starts_with("status:"))
            .ok_or_else(|| anyhow!("refused: status line missing"))?;
        let caps = status_line_re()
            .captures(&lines[idx])
            .ok_or_else(|| anyhow!("refused: status line could not be parsed"))?;
        lines[idx] = format!("{}{}{}", &caps[1], after, &caps[3]);
    }

    let new_fm_text = lines.join("\n");
    let start_prefix = if text.starts_with("---\r\n") {
        "---\r\n"
    } else {
        "---\n"
    };
    let out = format!("{}{}{}", start_prefix, new_fm_text, &text[end..]);

    let after_val: Value = serde_yaml::from_str(&new_fm_text)?;
    let after_fm = after_val
        .as_mapping()
        .ok_or_else(|| anyhow!("refused: rewritten frontmatter is not a map"))?;

    let strip = |m: &serde_yaml::Mapping| -> Vec<(Value, Value)> {
        m.iter()
            .filter(|(k, _)| !matches!(k.as_str(), Some("last_check") | Some("status")))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    };

    let mut want_lc = serde_yaml::Mapping::new();
    want_lc.insert(Value::String("result".into()), Value::String(result.into()));
    want_lc.insert(Value::String("at".into()), Value::String(at.into()));
    want_lc.insert(Value::String("by".into()), Value::String(by.into()));
    if let Some(ev) = evidence {
        want_lc.insert(Value::String("evidence".into()), Value::String(ev.into()));
    }

    if strip(after_fm) != strip(fm)
        || after_fm.get(Value::String("last_check".into())) != Some(&Value::Mapping(want_lc))
        || get_str(after_fm, "status") != Some(after.as_str())
        || last_check_problem(after_fm).is_some()
    {
        bail!("refused: the record's frontmatter could not be edited safely; nothing was written");
    }

    Ok((out, before, after))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_evidence_link_rejects_signed_and_secrets() {
        assert!(evidence_link_problem("https://github.com/org/repo/actions/runs/123").is_none());
        assert!(evidence_link_problem("https://example.com/a?X-Amz-Signature=deadbeef").is_some());
        assert!(evidence_link_problem("https://example.com/a?token=abc").is_some());
        assert!(evidence_link_problem("https://user:pass@example.com/a").is_some());
        assert!(evidence_link_problem("ftp://example.com/a").is_some());
        let aws_like = format!("https://example.com/{}{}", "AKIA", "0".repeat(16));
        assert!(evidence_link_problem(&aws_like).is_some());
    }

    #[test]
    fn test_secret_shapes() {
        let aws_like = format!("{}{}", "AKIA", "A".repeat(16));
        let gh_like = format!("{}{}", "ghp_", "a".repeat(36));
        assert!(has_secret_shape(&aws_like));
        assert!(has_secret_shape(&gh_like));
        assert!(!has_secret_shape("normal feature description"));
    }
}
