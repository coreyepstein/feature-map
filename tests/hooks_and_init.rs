use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_feature-map")
}

fn run_hook(
    dir: &Path,
    cache_home: &Path,
    args: &[&str],
    stdin_payload: &str,
    extra_env: &[(&str, &str)],
) -> (i32, String, String) {
    let mut cmd = Command::new(bin());
    cmd.current_dir(dir)
        .env("XDG_CACHE_HOME", cache_home)
        .env_remove("CODEX_SESSION_ID")
        .env_remove("CODEX_THREAD_ID")
        .env_remove("CODEX_CONVERSATION_ID")
        .env_remove("FEATURE_MAP_STOP_REMINDER")
        .env_remove("FEATURE_MAP_STRICT_PR_MERGE")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().expect("spawn hook");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin_payload.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn setup_repo(base: &Path) -> std::path::PathBuf {
    let repo = base.join("demo-app");
    fs::create_dir_all(repo.join("src/auth")).unwrap();
    fs::write(repo.join("src/auth/login.rs"), "pub fn login() {}\n").unwrap();
    fs::create_dir_all(repo.join(".feature-map/features/auth")).unwrap();
    fs::write(
        repo.join(".feature-map/features/auth/auth.login.md"),
        r#"---
id: auth.login
name: User login and sessions
area: auth
status: unverified
owner: alice
primary_repo: demo-app
repos:
  - demo-app
surfaces:
  - "web"
  - kind: route
    name: "POST /v1/auth/login"
paths:
  - repo: demo-app
    prefix: "src/auth/"
checks:
  - name: "auth staging canary"
    run: "in demo-app: .github/workflows/auth-canary.yml"
last_check:
  result: fail
  at: "2026-12-09T10:00:00Z"
  by: "ci"
depends_on: []
---

# User login and sessions

Authenticates users and manages signed session cookies.
"#,
    )
    .unwrap();
    let st = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["init", "-b", "main"])
        .status()
        .unwrap();
    assert!(st.success());
    let st = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["add", "."])
        .status()
        .unwrap();
    assert!(st.success());
    let st = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["commit", "-m", "init"])
        .env("GIT_AUTHOR_NAME", "Alice")
        .env("GIT_AUTHOR_EMAIL", "alice@example.com")
        .env("GIT_COMMITTER_NAME", "Alice")
        .env("GIT_COMMITTER_EMAIL", "alice@example.com")
        .status()
        .unwrap();
    assert!(st.success());

    let st = Command::new(bin())
        .current_dir(&repo)
        .arg("index")
        .status()
        .unwrap();
    assert!(st.success());
    repo
}

#[test]
fn scenario_9_all_five_harnesses_and_fail_open_invariants() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = setup_repo(tmp.path());
    let cache = tmp.path().join("xdg-cache");
    let login_abs = repo.join("src/auth/login.rs");

    // 1. Fail-open on invalid JSON
    let (code, _, _) = run_hook(
        &repo,
        &cache,
        &["hook", "pre-tool-use"],
        "not valid json",
        &[],
    );
    assert_eq!(code, 0);

    // 2. Claude Code: UserPromptSubmit injects <=600B card with owner + [LAST CHECK: FAIL]
    let claude_prompt = json!({
        "hook_event_name": "UserPromptSubmit",
        "session_id": "claude-s1",
        "cwd": repo,
        "prompt": "please debug auth.login session cookies"
    })
    .to_string();
    let (code, stdout, _) = run_hook(
        &repo,
        &cache,
        &["hook", "user-prompt-submit", "--host", "claude"],
        &claude_prompt,
        &[],
    );
    assert_eq!(code, 0);
    let doc: Value = serde_json::from_str(&stdout).unwrap();
    let ctx = doc["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(ctx.contains("<feature-card>"));
    assert!(ctx.contains("owner: alice"));
    assert!(ctx.contains("[LAST CHECK: FAIL]"));
    assert!(ctx.len() <= 600);

    // Deduplicated on second prompt in same session
    let (code, stdout2, _) = run_hook(
        &repo,
        &cache,
        &["hook", "user-prompt-submit", "--host", "claude"],
        &claude_prompt,
        &[],
    );
    assert_eq!(code, 0);
    assert!(
        stdout2.trim().is_empty(),
        "should not repeat card: {stdout2}"
    );

    // Verify Unix session permissions (0700 dir / 0600 file)
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let sessions_root = cache.join("feature-map/sessions");
        let mut found_shown = false;
        for entry in walkdir::WalkDir::new(&sessions_root).into_iter().flatten() {
            if entry.file_name() == "shown.txt" {
                let mode = fs::metadata(entry.path()).unwrap().permissions().mode() & 0o777;
                assert_eq!(mode, 0o600, "shown.txt must be 0600");
                let parent_mode = fs::metadata(entry.path().parent().unwrap())
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777;
                assert_eq!(parent_mode, 0o700, "session dir must be 0700");
                found_shown = true;
            }
        }
        assert!(found_shown);
    }

    // 3. Claude Code: PostToolUse Write new unclaimed source file -> note, plus Edit behavioral tracking + Stop opt-in reminder
    let claude_edit = json!({
        "hook_event_name": "PostToolUse",
        "session_id": "claude-s2",
        "cwd": repo,
        "tool_name": "Edit",
        "tool_input": { "file_path": login_abs },
        "tool_response": { "success": true }
    })
    .to_string();
    let (code, stdout, _) = run_hook(&repo, &cache, &["hook", "post-tool-use"], &claude_edit, &[]);
    assert_eq!(code, 0);
    assert!(stdout.contains("auth.login"));

    // Stop reminder off by default, fires when opted in, deduped on repeat
    let stop_payload =
        json!({ "hook_event_name": "Stop", "session_id": "claude-s2", "cwd": repo }).to_string();
    let (code, out_off, _) = run_hook(&repo, &cache, &["hook", "stop"], &stop_payload, &[]);
    assert_eq!(code, 0);
    assert!(out_off.trim().is_empty());

    let (code, out_on, _) = run_hook(
        &repo,
        &cache,
        &["hook", "stop"],
        &stop_payload,
        &[("FEATURE_MAP_STOP_REMINDER", "1")],
    );
    assert_eq!(code, 0);
    assert!(out_on.contains("auth.login"));

    // PostToolUse editing the feature record itself validates + reindexes in-process
    let rec_abs = repo.join(".feature-map/features/auth/auth.login.md");
    let rec_edit = json!({
        "hook_event_name": "PostToolUse",
        "session_id": "claude-s2",
        "cwd": repo,
        "tool_name": "Edit",
        "tool_input": { "file_path": rec_abs },
        "tool_response": { "success": true }
    })
    .to_string();
    let (code, _, _) = run_hook(&repo, &cache, &["hook", "post-tool-use"], &rec_edit, &[]);
    assert_eq!(code, 0);

    // 4. Codex: apply_patch extracts file path from patch body and injects card
    let codex_patch = json!({
        "hook_event_name": "PreToolUse",
        "thread_id": "codex-t1",
        "cwd": repo,
        "tool_name": "apply_patch",
        "tool_input": {
            "command": "*** Begin Patch\n*** Update File: src/auth/login.rs\n@@ -1 +1 @@\n-old\n+new\n*** End Patch\n"
        }
    })
    .to_string();
    let (code, stdout, _) = run_hook(
        &repo,
        &cache,
        &["hook", "pre-tool-use", "--host", "codex"],
        &codex_patch,
        &[],
    );
    assert_eq!(code, 0);
    let cdoc: Value = serde_json::from_str(&stdout).unwrap();
    assert!(cdoc["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap()
        .contains("auth.login"));

    // 5. Cursor: native `beforeSubmitPrompt` + `beforeReadFile`
    let cursor_prompt = json!({
        "cursor_version": "1.2.0",
        "hook_event_name": "beforeSubmitPrompt",
        "conversation_id": "cur-1",
        "workspace_roots": [repo],
        "prompt": "inspect auth.login cookie handling"
    })
    .to_string();
    let (code, stdout, _) = run_hook(
        &repo,
        &cache,
        &["hook", "user-prompt-submit", "--host", "auto"],
        &cursor_prompt,
        &[],
    );
    assert_eq!(code, 0);
    let curdoc: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(curdoc["continue"], true);
    assert!(curdoc["additional_context"]
        .as_str()
        .unwrap()
        .contains("auth.login"));

    // 6. Antigravity: camelCase payload returns valid Antigravity JSON decision
    let ag_payload = json!({
        "conversationId": "ag-conv-1",
        "workspacePaths": [repo],
        "toolCall": {
            "name": "edit_file",
            "args": { "Path": login_abs }
        }
    })
    .to_string();
    let (code, stdout, _) = run_hook(
        &repo,
        &cache,
        &["hook", "pre-tool-use", "--host", "auto"],
        &ag_payload,
        &[],
    );
    assert_eq!(code, 0);
    let agdoc: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(agdoc["decision"], "allow");

    // 7. OpenCode: plugin JSON bridge returns `{"context": "..."}`
    let oc_payload = json!({
        "host": "opencode",
        "event": "post-tool-use",
        "sessionId": "oc-1",
        "cwd": repo,
        "tool": "read",
        "args": { "path": "src/auth/login.rs" }
    })
    .to_string();
    let (code, stdout, _) = run_hook(
        &repo,
        &cache,
        &["hook", "post-tool-use", "--host", "opencode"],
        &oc_payload,
        &[],
    );
    assert_eq!(code, 0);
    let ocdoc: Value = serde_json::from_str(&stdout).unwrap();
    assert!(ocdoc["context"].as_str().unwrap().contains("auth.login"));

    // 8. PreToolUse `git commit` triggers in-process staged sync-diff
    fs::write(repo.join("src/auth/unclaimed.rs"), "pub fn extra() {}\n").unwrap();
    let _ = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["add", "src/auth/unclaimed.rs"])
        .status()
        .unwrap();
    let commit_payload = json!({
        "hook_event_name": "PreToolUse",
        "session_id": "claude-s3",
        "cwd": repo,
        "tool_name": "Bash",
        "tool_input": { "command": "git commit -m 'add extra'" }
    })
    .to_string();
    let (code, stdout, _) = run_hook(
        &repo,
        &cache,
        &["hook", "pre-tool-use"],
        &commit_payload,
        &[],
    );
    assert_eq!(code, 0);
    assert!(
        stdout.contains("auth.login"),
        "commit sync-diff should report touched feature: {stdout}"
    );
}

#[test]
fn scenario_10_init_all_harnesses_idempotent_and_non_clobbering() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("init-all-repo");
    fs::create_dir_all(repo.join(".claude")).unwrap();
    fs::create_dir_all(repo.join(".codex")).unwrap();
    fs::create_dir_all(repo.join(".cursor")).unwrap();
    fs::create_dir_all(repo.join(".agents")).unwrap();
    fs::create_dir_all(repo.join(".opencode/plugins")).unwrap();

    // Pre-existing user configs that MUST NOT be clobbered
    fs::write(
        repo.join(".claude/settings.json"),
        r#"{"theme":"dark","hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"echo existing"}]}]}}"#,
    )
    .unwrap();
    fs::write(
        repo.join(".mcp.json"),
        r#"{"mcpServers":{"existing-mcp":{"command":"node","args":["srv.js"]}}}"#,
    )
    .unwrap();
    fs::write(repo.join(".codex/config.toml"), "model = \"o4-mini\"\n").unwrap();
    fs::write(
        repo.join("AGENTS.md"),
        "# Existing Project Charter\n\nKeep me.\n",
    )
    .unwrap();
    fs::write(
        repo.join("opencode.json"),
        r#"{"model":"anthropic/claude","mcp":{"other":{"type":"local","command":["other"]}}}"#,
    )
    .unwrap();

    // Run 1: init --harness all --example --with-ci
    let out1 = Command::new(bin())
        .current_dir(&repo)
        .args([
            "init",
            "--harness",
            "all",
            "--example",
            "--with-ci",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        out1.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out1.stderr)
    );

    // Check preservation of all pre-existing user entries + creation of all harness artifacts
    let claude_settings: Value =
        serde_json::from_str(&fs::read_to_string(repo.join(".claude/settings.json")).unwrap())
            .unwrap();
    assert_eq!(claude_settings["theme"], "dark");
    assert_eq!(
        claude_settings["hooks"]["PreToolUse"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    let mcp_json: Value =
        serde_json::from_str(&fs::read_to_string(repo.join(".mcp.json")).unwrap()).unwrap();
    assert!(mcp_json["mcpServers"]["existing-mcp"].is_object());
    assert!(mcp_json["mcpServers"]["feature-map"].is_object());

    let codex_toml = fs::read_to_string(repo.join(".codex/config.toml")).unwrap();
    assert!(codex_toml.contains("model = \"o4-mini\""));
    assert!(codex_toml.contains("[mcp_servers.feature-map]"));

    let agents_md = fs::read_to_string(repo.join("AGENTS.md")).unwrap();
    assert!(agents_md.contains("# Existing Project Charter"));
    assert!(agents_md.contains("<!-- feature-map:start -->"));

    let ag_rule = fs::read_to_string(repo.join(".agents/rules/feature-map.md")).unwrap();
    assert!(ag_rule.contains("trigger: always_on"));

    let oc_plugin = fs::read_to_string(repo.join(".opencode/plugins/feature-map.ts")).unwrap();
    assert!(oc_plugin.starts_with("// feature-map-managed-plugin:v1"));

    let oc_json: Value =
        serde_json::from_str(&fs::read_to_string(repo.join("opencode.json")).unwrap()).unwrap();
    assert_eq!(oc_json["model"], "anthropic/claude");
    assert!(oc_json["mcp"]["other"].is_object());
    assert!(oc_json["mcp"]["feature-map"].is_object());

    assert!(repo.join(".cursor/hooks.json").is_file());
    assert!(repo.join(".cursor/mcp.json").is_file());
    assert!(repo.join(".cursor/rules/feature-map.mdc").is_file());
    assert!(repo.join(".agents/hooks.json").is_file());
    assert!(repo.join(".agents/skills/feature-map/SKILL.md").is_file());
    assert!(repo
        .join(".github/workflows/feature-map-audit.yml")
        .is_file());

    // Snapshot key files before second run
    let snap_claude = fs::read_to_string(repo.join(".claude/settings.json")).unwrap();
    let snap_cursor = fs::read_to_string(repo.join(".cursor/hooks.json")).unwrap();
    let snap_codex = fs::read_to_string(repo.join(".codex/config.toml")).unwrap();
    let snap_agents = fs::read_to_string(repo.join("AGENTS.md")).unwrap();

    // Run 2: idempotency check (must not duplicate anything)
    let out2 = Command::new(bin())
        .current_dir(&repo)
        .args([
            "init",
            "--harness",
            "all",
            "--example",
            "--with-ci",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(out2.status.success());

    assert_eq!(
        fs::read_to_string(repo.join(".claude/settings.json")).unwrap(),
        snap_claude
    );
    assert_eq!(
        fs::read_to_string(repo.join(".cursor/hooks.json")).unwrap(),
        snap_cursor
    );
    assert_eq!(
        fs::read_to_string(repo.join(".codex/config.toml")).unwrap(),
        snap_codex
    );
    assert_eq!(
        fs::read_to_string(repo.join("AGENTS.md")).unwrap(),
        snap_agents
    );
}
