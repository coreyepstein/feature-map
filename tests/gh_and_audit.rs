use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_feature-map")
}

#[cfg(unix)]
fn write_mock_gh(dir: &Path, script_body: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let gh_path = dir.join("gh");
    fs::write(
        &gh_path,
        format!("#!/usr/bin/env bash\nset -euo pipefail\n{script_body}\n"),
    )
    .unwrap();
    fs::set_permissions(&gh_path, fs::Permissions::from_mode(0o755)).unwrap();
    let orig_path = std::env::var("PATH").unwrap_or_default();
    format!("{}:{orig_path}", dir.display())
}

#[cfg(unix)]
#[test]
fn scenario_7_mocked_gh_sync_checks_branch_filter_job_skip_and_run_url() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("web-app");
    let mock_bin = tmp.path().join("mock-bin");
    fs::create_dir_all(&mock_bin).unwrap();
    fs::create_dir_all(repo.join(".feature-map/features/auth")).unwrap();
    fs::create_dir_all(repo.join(".feature-map/features/billing")).unwrap();

    fs::write(
        repo.join(".feature-map/features/auth/auth.login.md"),
        r#"---
id: auth.login
name: User login
area: auth
status: unverified
owner: alice
primary_repo: web-app
repos:
  - web-app
paths:
  - repo: web-app
    prefix: "src/auth/"
checks:
  - name: "auth canary"
    run: "in web-app: .github/workflows/auth-canary.yml job canary-live"
depends_on: []
---

# User login

Auth flow.
"#,
    )
    .unwrap();

    fs::write(
        repo.join(".feature-map/features/billing/billing.pay.md"),
        r#"---
id: billing.pay
name: Billing pay
area: billing
status: live
owner: bob
primary_repo: web-app
repos:
  - web-app
paths:
  - repo: web-app
    prefix: "src/billing/"
checks:
  - name: "billing smoke"
    run: "in web-app: .github/workflows/billing-smoke.yml"
last_check:
  result: pass
  at: "2026-12-01T00:00:00Z"
  by: "github-actions"
depends_on: []
---

# Billing pay

Payments.
"#,
    )
    .unwrap();

    let mock_script = r#"
CMD="$*"
if [[ "$CMD" == *"run list"* && "$CMD" == *"auth-canary.yml"* ]]; then
  cat <<'JSON'
[
  {"databaseId": 1001, "conclusion": "failure", "headBranch": "feat/pr", "event": "pull_request", "updatedAt": "2026-12-10T12:00:00Z", "url": "https://github.com/acme/web-app/actions/runs/1001"},
  {"databaseId": 1002, "conclusion": "success", "headBranch": "main", "event": "push", "updatedAt": "2026-12-10T11:00:00Z", "url": "https://github.com/acme/web-app/actions/runs/1002"},
  {"databaseId": 1003, "conclusion": "success", "headBranch": "main", "event": "workflow_dispatch", "updatedAt": "2026-12-10T10:00:00Z", "url": "https://github.com/acme/web-app/actions/runs/1003"}
]
JSON
  exit 0
fi
if [[ "$CMD" == *"actions/runs/1002/jobs"* ]]; then
  echo '{"jobs":[{"name":"canary-live","conclusion":"skipped"}]}'
  exit 0
fi
if [[ "$CMD" == *"actions/runs/1003/jobs"* ]]; then
  echo '{"jobs":[{"name":"canary-live","conclusion":"success"}]}'
  exit 0
fi
if [[ "$CMD" == *"run list"* && "$CMD" == *"billing-smoke.yml"* ]]; then
  echo '[{"databaseId": 2001, "conclusion": "failure", "headBranch": "main", "event": "schedule", "updatedAt": "2026-12-10T11:30:00Z", "url": "https://github.com/acme/web-app/actions/runs/2001"}]'
  exit 0
fi
if [[ "$CMD" == *"actions/runs/2001"* ]]; then
  echo '{"status":"completed","conclusion":"failure","path":".github/workflows/billing-smoke.yml","html_url":"https://github.com/acme/web-app/actions/runs/2001","updated_at":"2026-12-10T11:30:00Z","head_branch":"main","event":"schedule"}'
  exit 0
fi
echo "[]"
"#;
    let fake_path = write_mock_gh(&mock_bin, mock_script);

    let out = Command::new(bin())
        .current_dir(&repo)
        .env("PATH", &fake_path)
        .args(["sync-checks", "--org", "acme", "--reindex", "--json"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "stderr={stderr}\nstdout={stdout}");
    let doc: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(doc["recorded_count"], 2);
    assert_eq!(doc["pass_count"], 1);
    assert_eq!(doc["fail_count"], 1);

    // auth.login skipped PR run 1001 and skipped-job run 1002, recorded run 1003 -> live!
    let auth_text =
        fs::read_to_string(repo.join(".feature-map/features/auth/auth.login.md")).unwrap();
    assert!(auth_text.contains("status: live"), "auth_text={auth_text}");
    assert!(auth_text.contains("actions/runs/1003"));

    // billing.pay failed on main run 2001 -> live reverted to unverified!
    let bill_text =
        fs::read_to_string(repo.join(".feature-map/features/billing/billing.pay.md")).unwrap();
    assert!(
        bill_text.contains("status: unverified"),
        "bill_text={bill_text}"
    );
    assert!(bill_text.contains("result: fail"));
}

#[cfg(unix)]
#[test]
fn scenario_8_mocked_gh_audit_pr_strict_and_local_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("web-app");
    let mock_bin = tmp.path().join("mock-bin");
    fs::create_dir_all(&mock_bin).unwrap();
    fs::create_dir_all(repo.join("src/auth")).unwrap();
    fs::write(repo.join("src/auth/login.rs"), "pub fn login() {}\n").unwrap();
    fs::create_dir_all(repo.join(".feature-map/features/auth")).unwrap();
    fs::write(
        repo.join(".feature-map/features/auth/auth.login.md"),
        r#"---
id: auth.login
name: Login
area: auth
status: unverified
owner: alice
primary_repo: web-app
repos:
  - web-app
paths:
  - repo: web-app
    prefix: "src/auth/login.rs"
checks: none
depends_on: []
---

# Login

Auth flow.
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

    // Build index
    let st = Command::new(bin())
        .current_dir(&repo)
        .arg("index")
        .status()
        .unwrap();
    assert!(st.success());

    // 1. Local --paths --strict passes
    let out = Command::new(bin())
        .current_dir(&repo)
        .args(["audit", "--paths", "--strict", "--json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));

    // 2. Mocked `gh` PR that deletes claimed file `src/auth/login.rs` and adds unclaimed `src/new.rs`
    let mock_script = r#"
CMD="$*"
if [[ "$CMD" == *"pr view 77"* ]]; then
  echo '{"state":"OPEN","mergedAt":null,"title":"Remove login","headRefOid":"abcdef1","files":[{"path":"src/auth/login.rs"},{"path":"src/new.rs"}]}'
  exit 0
fi
if [[ "$CMD" == *"repos/acme/web-app/pulls/77/files"* ]]; then
  echo '[{"filename":"src/auth/login.rs","status":"removed"},{"filename":"src/new.rs","status":"added"}]'
  exit 0
fi
echo "[]"
"#;
    let fake_path = write_mock_gh(&mock_bin, mock_script);

    let out = Command::new(bin())
        .current_dir(&repo)
        .env("PATH", &fake_path)
        .args(["audit", "--pr", "acme/web-app#77", "--strict", "--json"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(2),
        "strict PR audit must exit 2 on deleted_but_claimed; stdout={}",
        String::from_utf8_lossy(&out.stdout)
    );
    let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["summary"]["strict_fail"], true);
    assert_eq!(doc["summary"]["deleted_but_claimed"], 1);
    assert_eq!(doc["summary"]["unclaimed_source"], 1);
    assert_eq!(
        doc["prs"][0]["deleted_but_claimed"][0]["feature"],
        "auth.login"
    );

    // 3. Hook 6: PreToolUse `gh pr merge` advisory (exit 0) vs `--strict-pr-merge` (exit 2)
    let cache = tmp.path().join("xdg-cache");
    let merge_payload = serde_json::json!({
        "hook_event_name": "PreToolUse",
        "session_id": "merge-s1",
        "cwd": repo,
        "tool_name": "Bash",
        "tool_input": { "command": "gh pr merge 77 -R acme/web-app --squash" }
    })
    .to_string();

    let run_hook_with_gh = |extra_args: &[&str]| {
        use std::io::Write;
        use std::process::Stdio;
        let mut child = Command::new(bin())
            .current_dir(&repo)
            .env("PATH", &fake_path)
            .env("XDG_CACHE_HOME", &cache)
            .args(extra_args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(merge_payload.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };

    let advisory = run_hook_with_gh(&["hook", "pre-tool-use", "--host", "claude"]);
    assert_eq!(advisory.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&advisory.stdout).contains("deleted-but-claimed"),
        "stdout={}",
        String::from_utf8_lossy(&advisory.stdout)
    );

    let strict = run_hook_with_gh(&[
        "hook",
        "pre-tool-use",
        "--host",
        "claude",
        "--strict-pr-merge",
    ]);
    assert_eq!(strict.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&strict.stderr).contains("auth.login"),
        "stderr={}",
        String::from_utf8_lossy(&strict.stderr)
    );
}

#[cfg(unix)]
#[test]
fn scenario_hook_7_post_tool_use_gh_run_view_syncs_last_check_in_process() {
    use std::io::Write;
    use std::process::Stdio;

    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("web-app");
    let mock_bin = tmp.path().join("mock-bin");
    let cache = tmp.path().join("xdg-cache");
    fs::create_dir_all(&mock_bin).unwrap();
    fs::create_dir_all(repo.join(".feature-map/features/auth")).unwrap();
    let rec = repo.join(".feature-map/features/auth/auth.login.md");
    fs::write(
        &rec,
        r#"---
id: auth.login
name: Login
area: auth
status: unverified
owner: alice
primary_repo: web-app
repos:
  - web-app
paths:
  - repo: web-app
    prefix: "src/auth/"
checks:
  - name: "auth canary"
    run: "in web-app: .github/workflows/auth-canary.yml"
depends_on: []
---

# Login

Auth.
"#,
    )
    .unwrap();

    let mock_script = r#"
echo '{"status":"completed","conclusion":"success","path":".github/workflows/auth-canary.yml","html_url":"https://github.com/acme/web-app/actions/runs/55566677","updated_at":"2026-12-10T15:00:00Z","head_branch":"main","event":"push"}'
"#;
    let fake_path = write_mock_gh(&mock_bin, mock_script);

    let payload = serde_json::json!({
        "hook_event_name": "PostToolUse",
        "session_id": "run-view-s1",
        "cwd": repo,
        "tool_name": "Bash",
        "tool_input": { "command": "gh run view 55566677 -R acme/web-app" },
        "tool_response": "URL: https://github.com/acme/web-app/actions/runs/55566677\ncompleted success"
    })
    .to_string();

    let mut child = Command::new(bin())
        .current_dir(&repo)
        .env("PATH", &fake_path)
        .env("XDG_CACHE_HOME", &cache)
        .args(["hook", "post-tool-use", "--host", "claude"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("auth.login (pass)"), "stdout={stdout}");
    let updated = fs::read_to_string(&rec).unwrap();
    assert!(updated.contains("status: live"), "updated={updated}");
    assert!(updated.contains("actions/runs/55566677"));
}
