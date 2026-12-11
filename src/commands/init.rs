//! `feature-map init`: scaffold `.feature-map/` (or multi-repo `feature-map.yaml`),
//! optional starter feature record, optional CI audit workflow, and idempotent,
//! non-destructive hook/MCP/skill/rule setup for Claude Code, Codex, Cursor,
//! Antigravity, and OpenCode.

use crate::index::rebuild_index_if_changed;
use crate::records::atomic_write;
use crate::workspace::{infer_repo_slug, normalize_path, rel_slash, Workspace};
use anyhow::{bail, Result};
use clap::Args;
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const TEMPLATE_SKILL: &str = include_str!("../../assets/templates/skill.md");
const TEMPLATE_CURSOR_RULE: &str = include_str!("../../assets/templates/cursor-rule.mdc");
const TEMPLATE_ANTIGRAVITY_RULE: &str = include_str!("../../assets/templates/antigravity-rule.md");
const TEMPLATE_OPENCODE_PLUGIN: &str = include_str!("../../assets/templates/opencode-plugin.ts");
const TEMPLATE_AGENTS_SNIPPET: &str = include_str!("../../assets/templates/agents-snippet.md");
const TEMPLATE_EXAMPLE_FEATURE: &str = include_str!("../../assets/templates/example-feature.md");
const TEMPLATE_GH_AUDIT: &str = include_str!("../../assets/templates/github-action-audit.yml");

const OPENCODE_MANAGED_MARKER: &str = "// feature-map-managed-plugin:v1";
const AGENTS_START: &str = "<!-- feature-map:start -->";
const AGENTS_END: &str = "<!-- feature-map:end -->";

#[derive(Debug, Args)]
pub struct InitArgs {
    /// Target workspace directory (defaults to current directory)
    #[arg(long)]
    pub dir: Option<PathBuf>,

    /// Initialize a multi-repo workspace with feature-map.yaml
    #[arg(long)]
    pub multi: bool,

    /// Create a starter example feature record (.feature-map/features/core/core.example.md)
    #[arg(long)]
    pub example: bool,

    /// Harnesses to configure: auto, claude, codex, cursor, antigravity, opencode, all, none (comma-separated or repeatable)
    #[arg(long, value_delimiter = ',')]
    pub harness: Vec<String>,

    /// Also create .github/workflows/feature-map-audit.yml
    #[arg(long)]
    pub with_ci: bool,

    /// Preview planned changes without writing files
    #[arg(long)]
    pub dry_run: bool,

    /// Print one JSON summary object
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Harness {
    Claude,
    Codex,
    Cursor,
    Antigravity,
    Opencode,
}

impl Harness {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Cursor => "cursor",
            Self::Antigravity => "antigravity",
            Self::Opencode => "opencode",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct InitAction {
    pub path: String,
    pub action: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct InitReport {
    pub root: String,
    pub mode: String,
    pub harnesses: Vec<String>,
    pub dry_run: bool,
    pub actions: Vec<InitAction>,
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn command_on_path(bin: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    for dir in std::env::split_paths(&path_var) {
        if dir.join(bin).is_file() {
            return true;
        }
        #[cfg(windows)]
        if dir.join(format!("{bin}.exe")).is_file() {
            return true;
        }
    }
    false
}

fn detect_harnesses(root: &Path) -> Vec<Harness> {
    let home = home_dir();
    let mut found = BTreeSet::new();

    if root.join(".claude").is_dir()
        || home.as_ref().is_some_and(|h| h.join(".claude").is_dir())
        || command_on_path("claude")
    {
        found.insert(Harness::Claude);
    }
    if root.join(".codex").is_dir()
        || home.as_ref().is_some_and(|h| h.join(".codex").is_dir())
        || command_on_path("codex")
    {
        found.insert(Harness::Codex);
    }
    if root.join(".cursor").is_dir()
        || home.as_ref().is_some_and(|h| h.join(".cursor").is_dir())
        || command_on_path("cursor")
    {
        found.insert(Harness::Cursor);
    }
    if root.join(".agents").is_dir()
        || home
            .as_ref()
            .is_some_and(|h| h.join(".gemini/antigravity").is_dir())
    {
        found.insert(Harness::Antigravity);
    }
    if root.join(".opencode").is_dir()
        || root.join("opencode.json").is_file()
        || home.as_ref().is_some_and(|h| h.join(".opencode").is_dir())
        || command_on_path("opencode")
    {
        found.insert(Harness::Opencode);
    }
    found.into_iter().collect()
}

fn resolve_harnesses(root: &Path, raw: &[String]) -> Result<Vec<Harness>> {
    if raw.is_empty() {
        return Ok(detect_harnesses(root));
    }
    let mut out = BTreeSet::new();
    for item in raw {
        match item.trim().to_ascii_lowercase().as_str() {
            "" => {}
            "none" => return Ok(Vec::new()),
            "auto" => {
                for h in detect_harnesses(root) {
                    out.insert(h);
                }
            }
            "all" => {
                out.insert(Harness::Claude);
                out.insert(Harness::Codex);
                out.insert(Harness::Cursor);
                out.insert(Harness::Antigravity);
                out.insert(Harness::Opencode);
            }
            "claude" => {
                out.insert(Harness::Claude);
            }
            "codex" => {
                out.insert(Harness::Codex);
            }
            "cursor" => {
                out.insert(Harness::Cursor);
            }
            "antigravity" => {
                out.insert(Harness::Antigravity);
            }
            "opencode" => {
                out.insert(Harness::Opencode);
            }
            other => {
                bail!(
                    "unknown --harness {:?} (expected: auto, claude, codex, cursor, antigravity, opencode, all, none)",
                    other
                );
            }
        }
    }
    Ok(out.into_iter().collect())
}

fn write_if_changed(
    root: &Path,
    path: &Path,
    content: &str,
    dry_run: bool,
    actions: &mut Vec<InitAction>,
) -> Result<()> {
    let rel = rel_slash(path, root);
    let existed = path.is_file();
    if let Ok(prev) = fs::read_to_string(path) {
        if prev == content {
            actions.push(InitAction {
                path: rel,
                action: "unchanged".to_string(),
            });
            return Ok(());
        }
    }
    if !dry_run {
        atomic_write(path, content.as_bytes())?;
    }
    actions.push(InitAction {
        path: rel,
        action: if existed { "updated" } else { "created" }.to_string(),
    });
    Ok(())
}

fn create_if_missing(
    root: &Path,
    path: &Path,
    content: &str,
    dry_run: bool,
    actions: &mut Vec<InitAction>,
) -> Result<()> {
    let rel = rel_slash(path, root);
    if path.exists() {
        actions.push(InitAction {
            path: rel,
            action: "kept".to_string(),
        });
        return Ok(());
    }
    if !dry_run {
        atomic_write(path, content.as_bytes())?;
    }
    actions.push(InitAction {
        path: rel,
        action: "created".to_string(),
    });
    Ok(())
}

fn read_json_object(path: &Path) -> Result<Map<String, Value>> {
    if !path.is_file() {
        return Ok(Map::new());
    }
    let raw = fs::read_to_string(path)?;
    if raw.trim().is_empty() {
        return Ok(Map::new());
    }
    let val: Value = serde_json::from_str(&raw)?;
    match val {
        Value::Object(m) => Ok(m),
        _ => bail!("{} is not a JSON object", path.display()),
    }
}

fn entry_has_feature_map_hook(entry: &Value) -> bool {
    if let Some(cmd) = entry.get("command").and_then(Value::as_str) {
        if cmd.contains("feature-map hook") {
            return true;
        }
    }
    if let Some(hooks) = entry.get("hooks").and_then(Value::as_array) {
        for h in hooks {
            if h.get("command")
                .and_then(Value::as_str)
                .is_some_and(|c| c.contains("feature-map hook"))
            {
                return true;
            }
        }
    }
    false
}

/// Merge `{ "hooks": { "<Event>": [ { "matcher": ..., "hooks": [{"type":"command","command":...}] } ] } }`
fn merge_claude_style_hooks(
    root: &Path,
    path: &Path,
    host_flag: &str,
    events: &[(&str, &str, Option<&str>)],
    dry_run: bool,
    actions: &mut Vec<InitAction>,
) -> Result<()> {
    let mut doc = read_json_object(path)?;
    let hooks_obj = doc
        .entry("hooks".to_string())
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("{} hooks field is not an object", path.display()))?;

    for (ev_key, sub_ev, matcher) in events {
        let list = hooks_obj
            .entry((*ev_key).to_string())
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or_else(|| anyhow::anyhow!("hooks.{ev_key} is not an array"))?;

        if list.iter().any(entry_has_feature_map_hook) {
            continue;
        }
        let cmd = format!("feature-map hook {sub_ev} --host {host_flag}");
        let mut group = Map::new();
        if let Some(m) = matcher {
            group.insert("matcher".to_string(), json!(m));
        }
        group.insert(
            "hooks".to_string(),
            json!([
                {
                    "type": "command",
                    "command": cmd,
                }
            ]),
        );
        list.push(Value::Object(group));
    }

    let rendered = format!("{}\n", serde_json::to_string_pretty(&Value::Object(doc))?);
    write_if_changed(root, path, &rendered, dry_run, actions)
}

fn merge_mcp_json(
    root: &Path,
    path: &Path,
    dry_run: bool,
    actions: &mut Vec<InitAction>,
) -> Result<()> {
    let mut doc = read_json_object(path)?;
    let servers = doc
        .entry("mcpServers".to_string())
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("{} mcpServers is not an object", path.display()))?;
    servers.entry("feature-map".to_string()).or_insert_with(|| {
        json!({
            "command": "feature-map",
            "args": ["mcp"]
        })
    });
    let rendered = format!("{}\n", serde_json::to_string_pretty(&Value::Object(doc))?);
    write_if_changed(root, path, &rendered, dry_run, actions)
}

fn merge_cursor_hooks(
    root: &Path,
    path: &Path,
    dry_run: bool,
    actions: &mut Vec<InitAction>,
) -> Result<()> {
    let mut doc = read_json_object(path)?;
    doc.entry("version".to_string()).or_insert_with(|| json!(1));
    let hooks_obj = doc
        .entry("hooks".to_string())
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("{} hooks is not an object", path.display()))?;

    let entries = [
        ("beforeSubmitPrompt", "user-prompt-submit"),
        ("beforeReadFile", "pre-tool-use"),
        ("preToolUse", "pre-tool-use"),
        ("afterFileEdit", "post-tool-use"),
        ("beforeShellExecution", "pre-tool-use"),
        ("afterShellExecution", "post-tool-use"),
        ("stop", "stop"),
    ];

    for (ev_key, sub_ev) in entries {
        let list = hooks_obj
            .entry(ev_key.to_string())
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or_else(|| anyhow::anyhow!("hooks.{ev_key} is not an array"))?;
        if list.iter().any(entry_has_feature_map_hook) {
            continue;
        }
        list.push(json!({
            "command": format!("feature-map hook {sub_ev} --host cursor")
        }));
    }

    let rendered = format!("{}\n", serde_json::to_string_pretty(&Value::Object(doc))?);
    write_if_changed(root, path, &rendered, dry_run, actions)
}

fn merge_antigravity_hooks(
    root: &Path,
    path: &Path,
    dry_run: bool,
    actions: &mut Vec<InitAction>,
) -> Result<()> {
    let mut doc = read_json_object(path)?;
    let hooks_obj = doc
        .entry("hooks".to_string())
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("{} hooks is not an object", path.display()))?;

    let entries = [
        ("SessionStart", "session-start"),
        ("PreToolUse", "pre-tool-use"),
        ("PostToolUse", "post-tool-use"),
        ("Stop", "stop"),
    ];

    for (ev_key, sub_ev) in entries {
        let list = hooks_obj
            .entry(ev_key.to_string())
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or_else(|| anyhow::anyhow!("hooks.{ev_key} is not an array"))?;
        if list.iter().any(entry_has_feature_map_hook) {
            continue;
        }
        list.push(json!({
            "command": format!("feature-map hook {sub_ev} --host antigravity")
        }));
    }

    let rendered = format!("{}\n", serde_json::to_string_pretty(&Value::Object(doc))?);
    write_if_changed(root, path, &rendered, dry_run, actions)
}

fn merge_codex_config_toml(
    root: &Path,
    path: &Path,
    dry_run: bool,
    actions: &mut Vec<InitAction>,
) -> Result<()> {
    let existing = fs::read_to_string(path).unwrap_or_default();
    if existing.contains("[mcp_servers.feature-map]")
        || existing.contains("[mcp_servers.\"feature-map\"]")
    {
        actions.push(InitAction {
            path: rel_slash(path, root),
            action: "unchanged".to_string(),
        });
        return Ok(());
    }
    let mut next = existing;
    if !next.is_empty() && !next.ends_with('\n') {
        next.push('\n');
    }
    if !next.is_empty() {
        next.push('\n');
    }
    next.push_str("[mcp_servers.feature-map]\ncommand = \"feature-map\"\nargs = [\"mcp\"]\n");
    write_if_changed(root, path, &next, dry_run, actions)
}

fn merge_agents_md(
    root: &Path,
    path: &Path,
    dry_run: bool,
    actions: &mut Vec<InitAction>,
) -> Result<()> {
    let existing = fs::read_to_string(path).unwrap_or_default();
    let snippet = TEMPLATE_AGENTS_SNIPPET.trim();
    let next = if let (Some(s), Some(e)) = (existing.find(AGENTS_START), existing.find(AGENTS_END))
    {
        if s < e {
            format!(
                "{}{}{}",
                &existing[..s],
                snippet,
                &existing[e + AGENTS_END.len()..]
            )
        } else {
            existing.clone()
        }
    } else if existing.trim().is_empty() {
        format!("{snippet}\n")
    } else {
        let mut out = existing.trim_end().to_string();
        out.push_str("\n\n");
        out.push_str(snippet);
        out.push('\n');
        out
    };
    write_if_changed(root, path, &next, dry_run, actions)
}

fn merge_opencode_json(
    root: &Path,
    path: &Path,
    dry_run: bool,
    actions: &mut Vec<InitAction>,
) -> Result<()> {
    let mut doc = read_json_object(path)?;
    let mcp = doc
        .entry("mcp".to_string())
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("{} mcp field is not an object", path.display()))?;
    mcp.entry("feature-map".to_string()).or_insert_with(|| {
        json!({
            "type": "local",
            "command": ["feature-map", "mcp"],
            "enabled": true
        })
    });
    let rendered = format!("{}\n", serde_json::to_string_pretty(&Value::Object(doc))?);
    write_if_changed(root, path, &rendered, dry_run, actions)
}

fn configure_harness(
    root: &Path,
    harness: Harness,
    dry_run: bool,
    actions: &mut Vec<InitAction>,
) -> Result<()> {
    match harness {
        Harness::Claude => {
            merge_claude_style_hooks(
                root,
                &root.join(".claude/settings.json"),
                "claude",
                &[
                    ("UserPromptSubmit", "user-prompt-submit", None),
                    (
                        "PreToolUse",
                        "pre-tool-use",
                        Some("Read|Edit|Write|MultiEdit|NotebookEdit|Bash"),
                    ),
                    (
                        "PostToolUse",
                        "post-tool-use",
                        Some("Read|Edit|Write|MultiEdit|NotebookEdit|Bash"),
                    ),
                    ("Stop", "stop", None),
                ],
                dry_run,
                actions,
            )?;
            merge_mcp_json(root, &root.join(".mcp.json"), dry_run, actions)?;
            write_if_changed(
                root,
                &root.join(".claude/skills/feature-map/SKILL.md"),
                TEMPLATE_SKILL,
                dry_run,
                actions,
            )?;
        }
        Harness::Codex => {
            merge_claude_style_hooks(
                root,
                &root.join(".codex/hooks.json"),
                "codex",
                &[
                    ("UserPromptSubmit", "user-prompt-submit", None),
                    ("PreToolUse", "pre-tool-use", None),
                    ("PostToolUse", "post-tool-use", None),
                    ("Stop", "stop", None),
                ],
                dry_run,
                actions,
            )?;
            merge_codex_config_toml(root, &root.join(".codex/config.toml"), dry_run, actions)?;
            write_if_changed(
                root,
                &root.join(".codex/skills/feature-map/SKILL.md"),
                TEMPLATE_SKILL,
                dry_run,
                actions,
            )?;
            merge_agents_md(root, &root.join("AGENTS.md"), dry_run, actions)?;
        }
        Harness::Cursor => {
            merge_cursor_hooks(root, &root.join(".cursor/hooks.json"), dry_run, actions)?;
            merge_mcp_json(root, &root.join(".cursor/mcp.json"), dry_run, actions)?;
            write_if_changed(
                root,
                &root.join(".cursor/rules/feature-map.mdc"),
                TEMPLATE_CURSOR_RULE,
                dry_run,
                actions,
            )?;
        }
        Harness::Antigravity => {
            merge_antigravity_hooks(root, &root.join(".agents/hooks.json"), dry_run, actions)?;
            write_if_changed(
                root,
                &root.join(".agents/rules/feature-map.md"),
                TEMPLATE_ANTIGRAVITY_RULE,
                dry_run,
                actions,
            )?;
            write_if_changed(
                root,
                &root.join(".agents/skills/feature-map/SKILL.md"),
                TEMPLATE_SKILL,
                dry_run,
                actions,
            )?;
        }
        Harness::Opencode => {
            let plugin_path = root.join(".opencode/plugins/feature-map.ts");
            if plugin_path.is_file() {
                let existing = fs::read_to_string(&plugin_path).unwrap_or_default();
                if existing.starts_with(OPENCODE_MANAGED_MARKER) {
                    write_if_changed(
                        root,
                        &plugin_path,
                        TEMPLATE_OPENCODE_PLUGIN,
                        dry_run,
                        actions,
                    )?;
                } else {
                    actions.push(InitAction {
                        path: rel_slash(&plugin_path, root),
                        action: "skipped (custom plugin)".to_string(),
                    });
                }
            } else {
                write_if_changed(
                    root,
                    &plugin_path,
                    TEMPLATE_OPENCODE_PLUGIN,
                    dry_run,
                    actions,
                )?;
            }
            merge_opencode_json(root, &root.join("opencode.json"), dry_run, actions)?;
        }
    }
    Ok(())
}

pub fn run(args: InitArgs) -> Result<i32> {
    let root = match args.dir {
        Some(d) => normalize_path(&d),
        None => std::env::current_dir()?,
    };
    if !args.dry_run {
        fs::create_dir_all(&root)?;
    }

    let map_dir = root.join(".feature-map");
    let features_dir = map_dir.join("features");
    let resources_dir = map_dir.join("resources");
    let repo_slug = infer_repo_slug(&root);
    let mut actions: Vec<InitAction> = Vec::new();

    if !args.dry_run {
        fs::create_dir_all(&features_dir)?;
        fs::create_dir_all(&resources_dir)?;
    }
    actions.push(InitAction {
        path: rel_slash(&features_dir, &root),
        action: if features_dir.is_dir() {
            "ensured".to_string()
        } else {
            "create-dir".to_string()
        },
    });
    actions.push(InitAction {
        path: rel_slash(&resources_dir, &root),
        action: if resources_dir.is_dir() {
            "ensured".to_string()
        } else {
            "create-dir".to_string()
        },
    });

    create_if_missing(
        &root,
        &map_dir.join("ignore.yaml"),
        "# Extra paths ignored when detecting unclaimed source files.\n# Supports *suffix, folder/file names, path/prefixes/, and repo:prefix.\nignore: []\n",
        args.dry_run,
        &mut actions,
    )?;

    if args.multi {
        let title = root
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Workspace");
        let yaml = format!(
            "title: {title}\nmap_dir: .feature-map\n# github_org: your-org\nrepos:\n  {repo_slug}:\n    path: .\n# authors:\n#   dev@example.com: dev\n"
        );
        create_if_missing(
            &root,
            &root.join("feature-map.yaml"),
            &yaml,
            args.dry_run,
            &mut actions,
        )?;
    }

    if args.example {
        let example_path = features_dir.join("core/core.example.md");
        let rendered = TEMPLATE_EXAMPLE_FEATURE.replace("{{REPO}}", &repo_slug);
        create_if_missing(&root, &example_path, &rendered, args.dry_run, &mut actions)?;
    }

    if args.with_ci {
        create_if_missing(
            &root,
            &root.join(".github/workflows/feature-map-audit.yml"),
            TEMPLATE_GH_AUDIT,
            args.dry_run,
            &mut actions,
        )?;
    }

    let harnesses = resolve_harnesses(&root, &args.harness)?;
    for h in &harnesses {
        configure_harness(&root, *h, args.dry_run, &mut actions)?;
    }

    if !args.dry_run {
        if let Ok(ws) = Workspace::discover(&root, None, None) {
            let changed = rebuild_index_if_changed(&ws)?;
            actions.push(InitAction {
                path: rel_slash(&ws.index_path, &root),
                action: if changed { "reindexed" } else { "unchanged" }.to_string(),
            });
        }
    }

    let report = InitReport {
        root: root.display().to_string(),
        mode: if args.multi {
            "multi-repo".to_string()
        } else {
            "single-repo".to_string()
        },
        harnesses: harnesses.iter().map(|h| h.as_str().to_string()).collect(),
        dry_run: args.dry_run,
        actions,
    };

    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        let prefix = if args.dry_run { "[dry-run] " } else { "" };
        println!(
            "{}Initialized feature-map ({}) at {}",
            prefix, report.mode, report.root
        );
        if report.harnesses.is_empty() {
            println!("  harnesses: none (pass --harness claude,codex,cursor,antigravity,opencode or --harness all)");
        } else {
            println!("  harnesses: {}", report.harnesses.join(", "));
        }
        for a in &report.actions {
            println!("  {:10} {}", a.action, a.path);
        }
    }
    Ok(0)
}
