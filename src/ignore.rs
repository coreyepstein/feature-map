//! Built-in and user-configured rules for paths a feature record should not claim
//! (tests, fixtures, generated output, vendored dependencies, config files).

use crate::commands::which::matches_prefix;
use crate::records::unsafe_text_re;
use crate::workspace::Workspace;
use serde_yaml::Value as YamlValue;
use std::collections::BTreeSet;
use std::fs;

pub const IGNORED_FOLDERS: &[&str] = &[
    "test",
    "tests",
    "__tests__",
    "spec",
    "specs",
    "e2e",
    "fixtures",
    "__fixtures__",
    "testdata",
    "snapshots",
    "__snapshots__",
    "mocks",
    "__mocks__",
    "generated",
    "__generated__",
    "gen",
    "vendor",
    "vendored",
    "third_party",
    "node_modules",
    "dist",
    "build",
    "target",
    "out",
    "coverage",
    "config",
    "configs",
];

pub const IGNORED_NAME_PARTS: &[&str] = &[
    ".test.",
    ".spec.",
    ".generated.",
    ".gen.",
    ".min.",
    ".config.",
    ".d.ts",
    "_test.",
    "_spec.",
    "_generated.",
];

pub const SOURCE_EXTENSIONS: &[&str] = &[
    "rs", "ts", "tsx", "js", "jsx", "mjs", "cjs", "py", "go", "rb", "java", "kt", "kts", "swift",
    "sh", "bash", "c", "h", "cc", "cpp", "hpp", "cs", "php", "vue", "svelte", "sql", "ex", "exs",
    "scala", "ps1",
];

pub fn ignored_by_default(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let mut parts = lower.split('/').collect::<Vec<_>>();
    let name = parts.pop().unwrap_or("");
    let source = name
        .rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && SOURCE_EXTENSIONS.contains(&ext));
    !source
        || name.starts_with("test_")
        || IGNORED_NAME_PARTS.iter().any(|part| name.contains(part))
        || parts
            .iter()
            .any(|folder| folder.starts_with('.') || IGNORED_FOLDERS.contains(folder))
}

/// One ignore entry:
/// - `*suffix` matches a filename ending
/// - `repo:prefix` scopes to one repo
/// - any entry containing `/` matches as a path prefix
/// - anything else matches any path segment
pub fn ignored_by_entry(entry: &str, repo: &str, path: &str) -> bool {
    if let Some(suffix) = entry.strip_prefix('*') {
        return !suffix.is_empty() && path.ends_with(suffix);
    }
    let prefix = match entry.split_once(':') {
        Some((only, prefix)) if only.eq_ignore_ascii_case(repo) => prefix,
        Some(_) => return false,
        None => entry,
    };
    if prefix.contains('/') {
        matches_prefix(prefix, path)
    } else {
        !prefix.is_empty() && path.split('/').any(|part| part == prefix)
    }
}

pub fn ignored(repo: &str, path: &str, extra: &[String]) -> bool {
    ignored_by_default(path) || extra.iter().any(|e| ignored_by_entry(e, repo, path))
}

pub fn load_ignore_entries(ws: &Workspace) -> Vec<String> {
    let mut keep = BTreeSet::new();
    let mut add = |raw: &str| {
        let t = raw.trim();
        if !t.is_empty()
            && t != "*"
            && !t.chars().any(char::is_whitespace)
            && !unsafe_text_re().is_match(t)
        {
            keep.insert(t.to_string());
        }
    };

    for item in &ws.config_ignore {
        add(item);
    }

    if let Ok(text) = fs::read_to_string(&ws.ignore_file) {
        if let Ok(val) = serde_yaml::from_str::<YamlValue>(&text) {
            if let Some(seq) = val
                .as_mapping()
                .and_then(|m| m.get(YamlValue::String("ignore".into())))
                .and_then(YamlValue::as_sequence)
            {
                for item in seq {
                    if let Some(s) = item.as_str() {
                        add(s);
                    }
                }
            }
        }
    }

    keep.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_ignore_non_source_tests_and_vendor() {
        assert!(ignored_by_default("README.md"));
        assert!(ignored_by_default("package.json"));
        assert!(ignored_by_default("src/foo.test.ts"));
        assert!(ignored_by_default("pkg/thing_test.go"));
        assert!(ignored_by_default("vendor/lib/a.go"));
        assert!(ignored_by_default(".github/workflows/ci.sh"));
        assert!(!ignored_by_default("src/main.rs"));
        assert!(!ignored_by_default("src/commands/sync.ts"));
        assert!(!ignored_by_default("src/contest.ts"));
    }

    #[test]
    fn entries_cover_suffix_prefix_repo_scoped_and_names() {
        let extra = vec![
            "*_tests.rs".to_string(),
            "scripts".to_string(),
            "web:src/legacy/".to_string(),
        ];
        assert!(ignored("api", "src/lib_tests.rs", &extra));
        assert!(ignored("api", "scripts/deploy.ts", &extra));
        assert!(ignored("web", "src/legacy/old.ts", &extra));
        assert!(!ignored("api", "src/legacy/old.ts", &extra));
        assert!(!ignored("api", "src/app.ts", &extra));
    }
}
