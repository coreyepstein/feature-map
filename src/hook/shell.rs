//! Shell command segment parser and Codex `apply_patch` path extractor.

use crate::workspace::read_bounded;
use std::path::Path;

const MAX_COMMAND_BYTES: usize = 8192;
const MAX_GIT_FILE_BYTES: u64 = 4096;

pub fn is_env_assignment(word: &str) -> bool {
    let Some((name, _)) = word.split_once('=') else {
        return false;
    };
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

pub fn split_shell_segments(input: &str) -> Vec<Vec<String>> {
    let mut segments: Vec<Vec<String>> = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_word = true;
                for sc in chars.by_ref() {
                    if sc == '\'' {
                        break;
                    }
                    cur.push(sc);
                }
            }
            '"' => {
                in_word = true;
                while let Some(dc) = chars.next() {
                    if dc == '"' {
                        break;
                    }
                    if dc == '\\' {
                        if let Some(&next) = chars.peek() {
                            if matches!(next, '"' | '\\' | '$' | '`' | '\n') {
                                let _ = chars.next();
                                if next != '\n' {
                                    cur.push(next);
                                }
                                continue;
                            }
                        }
                    }
                    cur.push(dc);
                }
            }
            '\\' => {
                if let Some(next) = chars.next() {
                    if next != '\n' {
                        in_word = true;
                        cur.push(next);
                    }
                }
            }
            '#' if !in_word => {
                for cc in chars.by_ref() {
                    if cc == '\n' {
                        if !words.is_empty() {
                            segments.push(std::mem::take(&mut words));
                        }
                        break;
                    }
                }
            }
            '\n' | ';' | '|' | '&' | '(' | ')' => {
                if in_word {
                    words.push(std::mem::take(&mut cur));
                    in_word = false;
                }
                if !words.is_empty() {
                    segments.push(std::mem::take(&mut words));
                }
            }
            ch if ch.is_whitespace() => {
                if in_word {
                    words.push(std::mem::take(&mut cur));
                    in_word = false;
                }
            }
            ch => {
                in_word = true;
                cur.push(ch);
            }
        }
    }
    if in_word {
        words.push(cur);
    }
    if !words.is_empty() {
        segments.push(words);
    }
    segments
}

fn join_dir(base: &str, path: &str) -> String {
    if path.starts_with('/') || base.is_empty() {
        path.to_owned()
    } else {
        format!("{}/{path}", base.trim_end_matches('/'))
    }
}

fn head_is_main(dir: &str) -> bool {
    let git = Path::new(dir).join(".git");
    let head = if git.is_dir() {
        git.join("HEAD")
    } else {
        let Some(bytes) = read_bounded(&git, MAX_GIT_FILE_BYTES) else {
            return false;
        };
        let text = String::from_utf8_lossy(&bytes);
        let Some(gitdir) = text
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("gitdir:"))
        else {
            return false;
        };
        Path::new(&join_dir(dir, gitdir.trim())).join("HEAD")
    };
    read_bounded(&head, MAX_GIT_FILE_BYTES).is_some_and(|bytes| {
        matches!(
            String::from_utf8_lossy(&bytes).trim(),
            "ref: refs/heads/main" | "ref: refs/heads/master"
        )
    })
}

fn bound_cmd(command: &str) -> &str {
    let mut cut = command.len().min(MAX_COMMAND_BYTES);
    while !command.is_char_boundary(cut) {
        cut -= 1;
    }
    &command[..cut]
}

fn valid_repo_slug(repo: &str) -> bool {
    let Some((owner, name)) = repo.split_once('/') else {
        return false;
    };
    if name.contains('/') {
        return false;
    }
    let ok = |s: &str| {
        !s.is_empty()
            && s.len() <= 128
            && s != "."
            && s != ".."
            && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    };
    ok(owner) && ok(name)
}

pub fn commit_dirs(command: &str, cwd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut dir = cwd.to_owned();
    for words in split_shell_segments(bound_cmd(command)) {
        let mut idx = 0;
        while words.get(idx).is_some_and(|w| is_env_assignment(w)) {
            idx += 1;
        }
        let Some(cmd) = words.get(idx).map(String::as_str) else {
            continue;
        };
        if cmd == "cd" {
            if let Some(target) = words.get(idx + 1) {
                if !target.starts_with('-') {
                    dir = join_dir(&dir, target);
                } else if target == "--" {
                    if let Some(t2) = words.get(idx + 2) {
                        dir = join_dir(&dir, t2);
                    }
                }
            }
            continue;
        }
        if cmd != "git" {
            continue;
        }
        let mut at = dir.clone();
        let mut i = idx + 1;
        while let Some(word) = words.get(i).map(String::as_str) {
            match word {
                "-C" => {
                    if let Some(target) = words.get(i + 1) {
                        at = join_dir(&at, target);
                    }
                    i += 2;
                }
                flag if flag.starts_with("-C") && flag.len() > 2 => {
                    at = join_dir(&at, &flag[2..]);
                    i += 1;
                }
                "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--config-env" => i += 2,
                flag if flag.starts_with('-') => i += 1,
                _ => break,
            }
        }
        if words.get(i).map(String::as_str) != Some("commit") {
            continue;
        }
        let rest = words.get(i + 1..).unwrap_or_default();
        if rest.iter().any(|w| w == "--dry-run") {
            continue;
        }
        if !at.is_empty() && !out.contains(&at) {
            out.push(at);
        }
    }
    out
}

pub fn pr_create_dirs(command: &str, cwd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut dir = cwd.to_owned();
    for words in split_shell_segments(bound_cmd(command)) {
        let mut idx = 0;
        while words.get(idx).is_some_and(|w| is_env_assignment(w)) {
            idx += 1;
        }
        let Some(cmd) = words.get(idx).map(String::as_str) else {
            continue;
        };
        if cmd == "cd" {
            if let Some(target) = words.get(idx + 1) {
                if !target.starts_with('-') {
                    dir = join_dir(&dir, target);
                } else if target == "--" {
                    if let Some(t2) = words.get(idx + 2) {
                        dir = join_dir(&dir, t2);
                    }
                }
            }
            continue;
        }
        if cmd == "gh"
            && words.get(idx + 1).map(String::as_str) == Some("pr")
            && words.get(idx + 2).map(String::as_str) == Some("create")
        {
            let rest = words.get(idx + 3..).unwrap_or_default();
            if !rest.iter().any(|w| w == "--dry-run" || w == "--web")
                && !dir.is_empty()
                && !out.contains(&dir)
            {
                out.push(dir.clone());
            }
        }
    }
    out
}

pub fn push_to_main_dirs(command: &str, cwd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut dir = cwd.to_owned();
    for words in split_shell_segments(bound_cmd(command)) {
        let mut idx = 0;
        while words.get(idx).is_some_and(|w| is_env_assignment(w)) {
            idx += 1;
        }
        let Some(cmd) = words.get(idx).map(String::as_str) else {
            continue;
        };
        if cmd == "cd" {
            if let Some(target) = words.get(idx + 1) {
                if !target.starts_with('-') {
                    dir = join_dir(&dir, target);
                } else if target == "--" {
                    if let Some(t2) = words.get(idx + 2) {
                        dir = join_dir(&dir, t2);
                    }
                }
            }
            continue;
        }
        if cmd != "git" {
            continue;
        }
        let mut at = dir.clone();
        let mut i = idx + 1;
        while let Some(word) = words.get(i).map(String::as_str) {
            match word {
                "-C" => {
                    if let Some(target) = words.get(i + 1) {
                        at = join_dir(&at, target);
                    }
                    i += 2;
                }
                flag if flag.starts_with("-C") && flag.len() > 2 => {
                    at = join_dir(&at, &flag[2..]);
                    i += 1;
                }
                "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--config-env" => i += 2,
                flag if flag.starts_with('-') => i += 1,
                _ => break,
            }
        }
        if words.get(i).map(String::as_str) != Some("push") {
            continue;
        }
        let rest = words.get(i + 1..).unwrap_or_default();
        let mut skip_push = false;
        let mut positionals: Vec<&str> = Vec::new();
        let mut after_double_dash = false;
        let mut j = 0;
        while let Some(w) = rest.get(j).map(String::as_str) {
            if after_double_dash {
                positionals.push(w);
                j += 1;
                continue;
            }
            match w {
                "--" => {
                    after_double_dash = true;
                    j += 1;
                }
                "--delete" | "-d" | "--tags" | "--mirror" | "--dry-run" | "-n" => {
                    skip_push = true;
                    break;
                }
                "-o" | "--push-option" | "--repo" | "--receive-pack" | "--exec" => {
                    j += 2;
                }
                flag if flag.starts_with('-') => j += 1,
                pos => {
                    positionals.push(pos);
                    j += 1;
                }
            }
        }
        if skip_push {
            continue;
        }
        let refspecs = positionals.get(1..).unwrap_or_default();
        let hits = if refspecs.is_empty() {
            head_is_main(&at)
        } else {
            refspecs.iter().any(|refspec| {
                let stripped = refspec.trim_start_matches('+');
                if stripped.starts_with(':') {
                    return false;
                }
                let target = stripped.rsplit(':').next().unwrap_or("");
                let target = target.strip_prefix("refs/heads/").unwrap_or(target);
                matches!(target, "main" | "master") || (target == "HEAD" && head_is_main(&at))
            })
        };
        if hits && !at.is_empty() && !out.contains(&at) {
            out.push(at);
        }
    }
    out
}

/// Extract `(owner/repo, pr_number)` targets from `gh pr merge` commands.
pub fn pr_merge_targets(
    command: &str,
    cwd: &str,
    default_slug: Option<&str>,
) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut dir = cwd.to_owned();
    for words in split_shell_segments(bound_cmd(command)) {
        let mut idx = 0;
        while words.get(idx).is_some_and(|w| is_env_assignment(w)) {
            idx += 1;
        }
        let Some(cmd) = words.get(idx).map(String::as_str) else {
            continue;
        };
        if cmd == "cd" {
            if let Some(target) = words.get(idx + 1) {
                if !target.starts_with('-') {
                    dir = join_dir(&dir, target);
                }
            }
            continue;
        }
        if cmd != "gh"
            || words.get(idx + 1).map(String::as_str) != Some("pr")
            || words.get(idx + 2).map(String::as_str) != Some("merge")
        {
            continue;
        }
        let rest = words.get(idx + 3..).unwrap_or_default();
        let mut repo_flag: Option<String> = None;
        let mut pr_num: Option<u64> = None;
        let mut pr_url_target: Option<(String, u64)> = None;
        let mut j = 0;
        while let Some(w) = rest.get(j).map(String::as_str) {
            match w {
                "-R" | "--repo" => {
                    if let Some(r) = rest.get(j + 1) {
                        if valid_repo_slug(r) {
                            repo_flag = Some(r.clone());
                        }
                    }
                    j += 2;
                }
                flag if flag.starts_with("--repo=") => {
                    let r = &flag["--repo=".len()..];
                    if valid_repo_slug(r) {
                        repo_flag = Some(r.to_owned());
                    }
                    j += 1;
                }
                "-t"
                | "--subject"
                | "-b"
                | "--body"
                | "-F"
                | "--body-file"
                | "--match-head-commit"
                | "--author-email" => {
                    j += 2;
                }
                flag if flag.starts_with('-') => j += 1,
                pos => {
                    if let Some(tail) = pos.strip_prefix("https://github.com/") {
                        let parts: Vec<&str> = tail.split('/').collect();
                        if parts.len() >= 4 && parts[2] == "pull" {
                            if let Ok(n) = parts[3].parse::<u64>() {
                                let slug = format!("{}/{}", parts[0], parts[1]);
                                if valid_repo_slug(&slug) && n > 0 {
                                    pr_url_target = Some((slug, n));
                                }
                            }
                        }
                    } else if let Ok(n) = pos.trim_start_matches('#').parse::<u64>() {
                        if n > 0 {
                            pr_num = Some(n);
                        }
                    }
                    j += 1;
                }
            }
        }
        if let Some(t) = pr_url_target {
            if !out.contains(&t) {
                out.push(t);
            }
        } else if let Some(n) = pr_num {
            let inferred_slug = repo_flag
                .or_else(|| {
                    crate::workspace::git_origin_url(Path::new(&dir))
                        .and_then(|u| crate::workspace::parse_github_slug(&u))
                })
                .or_else(|| default_slug.map(str::to_string));
            if let Some(slug) = inferred_slug {
                let target = (slug, n);
                if !out.contains(&target) {
                    out.push(target);
                }
            }
        }
    }
    out
}

pub fn gh_run_url_from_event(command: &str, response_text: &str) -> Option<String> {
    let mut saw_gh_run = false;
    let mut cmd_repo: Option<String> = None;
    let mut cmd_run_id: Option<String> = None;
    for words in split_shell_segments(bound_cmd(command)) {
        let mut idx = 0;
        while words.get(idx).is_some_and(|w| is_env_assignment(w)) {
            idx += 1;
        }
        if words.get(idx).map(String::as_str) != Some("gh") {
            continue;
        }
        if words.get(idx + 1).map(String::as_str) == Some("run")
            && matches!(
                words.get(idx + 2).map(String::as_str),
                Some("view" | "watch")
            )
        {
            saw_gh_run = true;
            let rest = words.get(idx + 3..).unwrap_or_default();
            let mut j = 0;
            while let Some(w) = rest.get(j).map(String::as_str) {
                match w {
                    "-R" | "--repo" => {
                        if let Some(r) = rest.get(j + 1) {
                            if valid_repo_slug(r) {
                                cmd_repo = Some(r.clone());
                            }
                        }
                        j += 2;
                    }
                    flag if flag.starts_with("--repo=") => {
                        let r = &flag["--repo=".len()..];
                        if valid_repo_slug(r) {
                            cmd_repo = Some(r.to_owned());
                        }
                        j += 1;
                    }
                    "-i" | "--interval" | "--job" | "--jq" | "--json" | "-q" | "-t"
                    | "--template" => {
                        j += 2;
                    }
                    flag if flag.starts_with('-') => j += 1,
                    pos if pos.len() >= 6 && pos.bytes().all(|b| b.is_ascii_digit()) => {
                        cmd_run_id = Some(pos.to_owned());
                        j += 1;
                    }
                    _ => j += 1,
                }
            }
        }
    }
    if !saw_gh_run {
        return None;
    }

    let prefix = "https://github.com/";
    let mut r_end = response_text.len().min(32 * 1024);
    while !response_text.is_char_boundary(r_end) {
        r_end -= 1;
    }
    let hay = &response_text[..r_end];
    let mut pos = 0;
    while let Some(rel) = hay[pos..].find(prefix) {
        let start = pos + rel;
        let tail = &hay[start + prefix.len()..];
        let seg_end = tail
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-')))
            .unwrap_or(tail.len());
        let path = &tail[..seg_end];
        let parts: Vec<&str> = path.split('/').collect();
        if parts.len() >= 5
            && parts[2] == "actions"
            && parts[3] == "runs"
            && parts[4].len() >= 6
            && parts[4].bytes().all(|b| b.is_ascii_digit())
            && valid_repo_slug(&format!("{}/{}", parts[0], parts[1]))
        {
            return Some(format!(
                "https://github.com/{}/{}/actions/runs/{}",
                parts[0], parts[1], parts[4]
            ));
        }
        pos = start + prefix.len();
    }
    if let (Some(repo), Some(run_id)) = (cmd_repo, cmd_run_id) {
        let low = hay.to_ascii_lowercase();
        if low.contains("completed") || low.contains("success") || low.contains("failure") {
            return Some(format!("https://github.com/{repo}/actions/runs/{run_id}"));
        }
    }
    None
}

/// Extract file paths touched by a Codex `apply_patch` payload (supports both
/// `*** Update/Add/Delete File:` headers and unified diff `+++ b/` headers).
pub fn patch_paths(patch: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in patch.lines() {
        let trimmed = line.trim();
        let extracted = trimmed
            .strip_prefix("*** Update File:")
            .or_else(|| trimmed.strip_prefix("*** Add File:"))
            .or_else(|| trimmed.strip_prefix("*** Delete File:"))
            .or_else(|| trimmed.strip_prefix("*** Move to:"))
            .or_else(|| trimmed.strip_prefix("+++ b/"))
            .or_else(|| trimmed.strip_prefix("--- a/"));
        if let Some(raw) = extracted {
            let p = raw.trim();
            if !p.is_empty() && p != "/dev/null" && !out.iter().any(|x| x == p) {
                out.push(p.to_string());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_commit_pr_merge_run_url_and_patch() {
        assert!(commit_dirs(r#"echo "git commit -m hi""#, "/r").is_empty());
        assert_eq!(commit_dirs("git -C /w commit -m fix", "/r"), vec!["/w"]);
        assert_eq!(
            pr_create_dirs("cd sub && gh pr create --fill", "/r"),
            vec!["/r/sub"]
        );
        assert_eq!(
            pr_merge_targets("gh pr merge 42 -R acme/web --squash", "/r", None),
            vec![("acme/web".to_string(), 42)]
        );
        assert_eq!(
            gh_run_url_from_event(
                "gh run view 99887766 -R acme/web",
                "URL: https://github.com/acme/web/actions/runs/99887766\ncompleted success"
            ),
            Some("https://github.com/acme/web/actions/runs/99887766".to_string())
        );
        let patch =
            "*** Begin Patch\n*** Update File: src/auth/login.rs\n@@ -1 +1 @@\n*** End Patch\n";
        assert_eq!(patch_paths(patch), vec!["src/auth/login.rs"]);
    }
}
