use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_feature-map")
}

fn git(dir: &Path, args: &[&str]) {
    let st = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "Alice Dev")
        .env("GIT_AUTHOR_EMAIL", "alice@example.com")
        .env("GIT_COMMITTER_NAME", "Alice Dev")
        .env("GIT_COMMITTER_EMAIL", "alice@example.com")
        .status()
        .expect("run git");
    assert!(st.success(), "git {:?} failed", args);
}

fn run_cli(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(bin())
        .current_dir(dir)
        .args(args)
        .output()
        .expect("run feature-map");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn scenario_1_single_repo_lifecycle_and_omitted_repo_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("shop-app");
    fs::create_dir_all(repo.join("src/auth")).unwrap();
    fs::create_dir_all(repo.join("src/billing")).unwrap();
    fs::write(repo.join("src/auth/login.rs"), "pub fn login() {}\n").unwrap();
    fs::write(repo.join("src/billing/pay.rs"), "pub fn pay() {}\n").unwrap();
    git(&repo, &["init", "-b", "main"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "initial"]);

    // init --example --harness none
    let (code, stdout, stderr) = run_cli(&repo, &["init", "--example", "--harness", "none"]);
    assert_eq!(code, 0, "stderr={stderr}\nstdout={stdout}");
    assert!(repo
        .join(".feature-map/features/core/core.example.md")
        .is_file());
    assert!(repo.join(".feature-map/index.json").is_file());

    // Add two records omitting `repo:` in `paths:` (single-repo ergonomics)
    fs::create_dir_all(repo.join(".feature-map/features/auth")).unwrap();
    fs::write(
        repo.join(".feature-map/features/auth/auth.login.md"),
        r#"---
id: auth.login
name: User login
area: auth
status: unverified
owner: alice
surfaces:
  - "web"
  - kind: route
    name: "POST /login"
paths:
  - prefix: "src/auth/"
checks:
  - name: "auth staging e2e"
    run: "in shop-app: .github/workflows/auth-e2e.yml"
depends_on: []
---

# User login

Authenticates users and issues session tokens.
"#,
    )
    .unwrap();

    fs::create_dir_all(repo.join(".feature-map/features/billing")).unwrap();
    fs::write(
        repo.join(".feature-map/features/billing/billing.pay.md"),
        r#"---
id: billing.pay
name: Payment checkout
area: billing
status: unverified
owner: bob
surfaces:
  - "api"
paths:
  - prefix: "src/billing/"
shared_paths:
  - prefix: "src/auth/"
checks: none
depends_on:
  - auth.login
---

# Payment checkout

Processes card payments.
"#,
    )
    .unwrap();

    // Remove broad example record so overlaps / which stay crisp
    fs::remove_file(repo.join(".feature-map/features/core/core.example.md")).unwrap();

    // Validate + reindex from nested directory (upward discovery!)
    let (code, stdout, stderr) =
        run_cli(&repo.join("src/auth"), &["validate", "--reindex", "--json"]);
    assert_eq!(code, 0, "stderr={stderr}\nstdout={stdout}");
    let vdoc: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(vdoc["ok"], true);
    assert_eq!(vdoc["records"], 2);

    // index --check is clean
    let (code, _, _) = run_cli(&repo, &["index", "--check"]);
    assert_eq!(code, 0);

    // 1-arg `which` in single-repo mode resolves owner + shared consumer
    let (code, stdout, _) = run_cli(&repo, &["which", "src/auth/login.rs", "--json"]);
    assert_eq!(code, 0);
    let wdoc: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(wdoc["repo"], "shop-app");
    assert_eq!(wdoc["owners"][0]["id"], "auth.login");
    assert_eq!(wdoc["also_used_by"][0]["id"], "billing.pay");

    // search
    let (code, stdout, _) = run_cli(&repo, &["search", "session tokens", "--json"]);
    assert_eq!(code, 0);
    let sdoc: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(sdoc["hits"][0]["id"], "auth.login");

    // health
    let (code, stdout, _) = run_cli(&repo, &["health", "--json"]);
    assert_eq!(code, 0);
    let hdoc: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(hdoc["records"], 2);
    assert_eq!(hdoc["states"]["never"], 1);
    assert_eq!(hdoc["states"]["none"], 1);

    // overlaps
    let (code, stdout, _) = run_cli(&repo, &["overlaps", "--json"]);
    assert_eq!(code, 0);
    let odoc: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(odoc["counts"]["identical_prefix_claims"], 0);
}

#[test]
fn scenario_2_multi_repo_and_real_git_worktree_resolution() {
    let tmp = tempfile::tempdir().unwrap();
    let ws_root = tmp.path().join("acme-ws");
    let web = ws_root.join("repos/web");
    let api = ws_root.join("repos/api");
    fs::create_dir_all(web.join("src/checkout")).unwrap();
    fs::create_dir_all(api.join("src/orders")).unwrap();
    fs::write(web.join("src/checkout/cart.ts"), "export const cart = 1;\n").unwrap();
    fs::write(api.join("src/orders/create.rs"), "pub fn create() {}\n").unwrap();

    git(&web, &["init", "-b", "main"]);
    git(&web, &["add", "."]);
    git(&web, &["commit", "-m", "init web"]);
    git(&api, &["init", "-b", "main"]);
    git(&api, &["add", "."]);
    git(&api, &["commit", "-m", "init api"]);

    // Create a real external git worktree of `web`
    let wt = tmp.path().join("external-wt-checkout");
    git(
        &web,
        &["worktree", "add", "-b", "feat/cart", wt.to_str().unwrap()],
    );

    fs::create_dir_all(ws_root.join(".feature-map/features/billing")).unwrap();
    fs::create_dir_all(ws_root.join(".feature-map/resources")).unwrap();
    fs::write(
        ws_root.join("feature-map.yaml"),
        "title: Acme Platform\ngithub_org: acme\nrepos:\n  web: ./repos/web\n  api:\n    path: ./repos/api\n    github: acme/orders-api\n",
    )
    .unwrap();
    fs::write(
        ws_root.join(".feature-map/resources/pg-orders.yaml"),
        "id: pg-orders\nname: Orders DB\nkind: database\nrepo: api\ndesc: Primary Postgres database.\n",
    )
    .unwrap();
    fs::write(
        ws_root.join(".feature-map/features/billing/billing.cart.md"),
        r#"---
id: billing.cart
name: Shopping cart
area: billing
status: unverified
owner: alice
primary_repo: web
repos:
  - web
  - api
paths:
  - repo: web
    prefix: "src/checkout/"
  - repo: api
    prefix: "src/orders/"
runs_on:
  - pg-orders
checks: none
depends_on: []
---

# Shopping cart

Multi-repo checkout flow.
"#,
    )
    .unwrap();

    let (code, _, stderr) = run_cli(&ws_root, &["validate", "--reindex"]);
    assert_eq!(code, 0, "stderr={stderr}");

    // `which` resolves an absolute path inside the external git worktree back to repo `web`!
    let wt_file = wt.join("src/checkout/cart.ts");
    let (code, stdout, stderr) = run_cli(&ws_root, &["which", wt_file.to_str().unwrap(), "--json"]);
    assert_eq!(code, 0, "stderr={stderr}\nstdout={stdout}");
    let wdoc: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(wdoc["repo"], "web");
    assert_eq!(wdoc["owners"][0]["id"], "billing.cart");

    // Audit --paths passes across both repos
    let (code, stdout, stderr) = run_cli(&ws_root, &["audit", "--paths", "--strict", "--json"]);
    assert_eq!(code, 0, "stderr={stderr}\nstdout={stdout}");
    let adoc: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(adoc["summary"]["missing_paths"], 0);
    assert_eq!(adoc["paths"]["checked_paths"], 2);
}

#[test]
fn scenario_3_secret_and_symlink_guards() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("sec-repo");
    fs::create_dir_all(repo.join(".feature-map/features/auth")).unwrap();

    // 1. Secret in record rejected by validate
    let fake_aws = format!("{}0000000000000000", "AKIA");
    fs::write(
        repo.join(".feature-map/features/auth/auth.bad.md"),
        format!(
            "---\nid: auth.bad\nname: Bad\narea: auth\nstatus: unverified\npaths:\n  - prefix: \"src/\"\nchecks:\n  - name: \"e2e\"\n    run: \"echo ok\"\n---\n\nLeaked key {fake_aws}\n"
        ),
    )
    .unwrap();
    let (code, stdout, _) = run_cli(&repo, &["validate", "--json"]);
    assert_eq!(code, 1);
    assert!(stdout.contains("secret shape"), "stdout={stdout}");

    // Replace with clean record
    fs::write(
        repo.join(".feature-map/features/auth/auth.bad.md"),
        "---\nid: auth.bad\nname: Clean\narea: auth\nstatus: unverified\npaths:\n  - prefix: \"src/\"\nchecks:\n  - name: \"e2e\"\n    run: \"echo ok\"\n---\n\nClean description.\n",
    )
    .unwrap();

    // 2. Signed URL rejected by record-check
    let (code, _, stderr) = run_cli(
        &repo,
        &[
            "record-check",
            "auth.bad",
            "e2e",
            "pass",
            "--evidence",
            "https://s3.example.com/report.html?X-Amz-Signature=deadbeef",
            "--by",
            "alice",
        ],
    );
    assert_eq!(code, 1);
    assert!(stderr.contains("signed"), "stderr={stderr}");

    // 3. Secret note rejected by annotate
    let fake_gh = format!("{}{}", "ghp_", "a".repeat(36));
    let (code, _, stderr) = run_cli(
        &repo,
        &[
            "annotate",
            "auth.bad",
            "--note",
            &format!("token {fake_gh}"),
        ],
    );
    assert_eq!(code, 1);
    assert!(stderr.contains("secret"), "stderr={stderr}");

    // 4. Symlinked record rejected by validate and record-check (Unix)
    #[cfg(unix)]
    {
        let outside = tmp.path().join("outside.md");
        fs::write(
            &outside,
            "---\nid: auth.link\nname: Link\narea: auth\nstatus: unverified\npaths: []\nchecks:\n  - name: \"e2e\"\n    run: \"echo ok\"\n---\n\nOutside.\n",
        )
        .unwrap();
        std::os::unix::fs::symlink(
            &outside,
            repo.join(".feature-map/features/auth/auth.link.md"),
        )
        .unwrap();

        let (code, stdout, _) = run_cli(&repo, &["validate", "--json"]);
        assert_eq!(code, 1);
        assert!(stdout.contains("symlink"), "stdout={stdout}");

        let (code, _, stderr) = run_cli(
            &repo,
            &["record-check", "auth.link", "e2e", "pass", "--by", "alice"],
        );
        assert_eq!(code, 1);
        assert!(stderr.contains("symlink"), "stderr={stderr}");
    }
}

#[test]
fn scenario_4_atomic_record_check_and_annotate_invariants() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("app");
    fs::create_dir_all(repo.join(".feature-map/features/billing")).unwrap();
    let rec = repo.join(".feature-map/features/billing/billing.invoice.md");
    fs::write(
        &rec,
        r#"---
id: billing.invoice
name: Invoice generation
area: billing
status: unverified
owner: unknown
primary_repo: app
repos:
  - app
paths:
  - repo: app
    prefix: "src/invoices/"
checks:
  - name: "invoice pdf canary"
    run: "in app: npm run canary:invoice"
depends_on: []
---

# Invoice generation

Generates monthly PDF invoices.
"#,
    )
    .unwrap();

    // Unknown check name refused
    let (code, _, stderr) = run_cli(
        &repo,
        &[
            "record-check",
            "billing.invoice",
            "wrong check",
            "pass",
            "--by",
            "ci",
        ],
    );
    assert_eq!(code, 1);
    assert!(stderr.contains("does not list a check"));

    // Pass transitions unverified -> live
    let (code, stdout, stderr) = run_cli(
        &repo,
        &[
            "record-check",
            "billing.invoice",
            "invoice pdf canary",
            "pass",
            "--evidence",
            "https://github.com/acme/app/actions/runs/555",
            "--by",
            "ci-bot",
            "--reindex",
            "--json",
        ],
    );
    assert_eq!(code, 0, "stderr={stderr}\nstdout={stdout}");
    let rdoc: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(rdoc["status_before"], "unverified");
    assert_eq!(rdoc["status_after"], "live");
    assert_eq!(rdoc["reindexed"], true);

    // Fail transitions live -> unverified
    let (code, stdout, _) = run_cli(
        &repo,
        &[
            "record-check",
            "billing.invoice",
            "invoice pdf canary",
            "fail",
            "--by",
            "ci-bot",
            "--json",
        ],
    );
    assert_eq!(code, 0);
    let rdoc2: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(rdoc2["status_before"], "live");
    assert_eq!(rdoc2["status_after"], "unverified");

    // Annotate preserves checks & last_check, and is idempotent on repeat
    let (code, stdout, stderr) = run_cli(
        &repo,
        &[
            "annotate",
            "billing.invoice",
            "--owner",
            "alice",
            "--add-path",
            "src/pdf/",
            "--note",
            "Added PDF renderer module.",
            "--reindex",
            "--json",
        ],
    );
    assert_eq!(code, 0, "stderr={stderr}\nstdout={stdout}");
    let adoc: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(adoc["changed"], true);

    let after_first = fs::read_to_string(&rec).unwrap();
    assert!(after_first.contains("owner: alice"));
    assert!(after_first.contains("src/pdf/"));
    assert!(after_first.contains("invoice pdf canary"));
    assert!(after_first.contains("last_check:"));
    assert!(after_first.contains("Added PDF renderer module."));

    // Repeating exact annotate is a no-op
    let (code, stdout, _) = run_cli(
        &repo,
        &[
            "annotate",
            "billing.invoice",
            "--owner",
            "alice",
            "--add-path",
            "src/pdf/",
            "--note",
            "Added PDF renderer module.",
            "--json",
        ],
    );
    assert_eq!(code, 0);
    let adoc2: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(adoc2["changed"], false);
    assert_eq!(fs::read_to_string(&rec).unwrap(), after_first);
}

#[test]
fn scenario_5_sync_diff_renames_deletes_and_unclaimed() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("diff-app");
    fs::create_dir_all(repo.join("src/auth")).unwrap();
    fs::create_dir_all(repo.join("src/legacy")).unwrap();
    fs::write(
        repo.join("src/auth/login.rs"),
        "pub fn login() { println!(\"hello world login handler\"); }\n",
    )
    .unwrap();
    fs::write(repo.join("src/legacy/old.rs"), "pub fn old() {}\n").unwrap();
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
primary_repo: diff-app
repos:
  - diff-app
paths:
  - repo: diff-app
    prefix: "src/auth/login.rs"
  - repo: diff-app
    prefix: "src/legacy/"
checks: none
depends_on: []
---

# Login

Handles login.
"#,
    )
    .unwrap();

    git(&repo, &["init", "-b", "main"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "base"]);

    // Rename exact file, empty legacy folder, add unclaimed new source file
    git(&repo, &["mv", "src/auth/login.rs", "src/auth/signin.rs"]);
    git(&repo, &["rm", "src/legacy/old.rs"]);
    fs::create_dir_all(repo.join("src/brand_new")).unwrap();
    fs::write(repo.join("src/brand_new/mod.rs"), "pub fn brand_new() {}\n").unwrap();
    git(&repo, &["add", "src/brand_new/mod.rs"]);

    // Dry-run staged diff first
    let (code, stdout, stderr) = run_cli(&repo, &["sync-diff", "--staged", "--json"]);
    assert_eq!(code, 0, "stderr={stderr}\nstdout={stdout}");
    let dry: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(dry["apply"], false);
    assert_eq!(dry["planned_renames"].as_array().unwrap().len(), 1);
    assert_eq!(dry["emptied_folders"].as_array().unwrap().len(), 1);
    assert_eq!(
        dry["unclaimed_source"][0].as_str(),
        Some("diff-app:src/brand_new/mod.rs")
    );

    // Apply staged diff with --reindex
    let (code, stdout, stderr) = run_cli(
        &repo,
        &["sync-diff", "--staged", "--apply", "--reindex", "--json"],
    );
    assert_eq!(code, 0, "stderr={stderr}\nstdout={stdout}");
    let applied: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(applied["reindexed"], true);
    let updated_text = fs::read_to_string(&rec).unwrap();
    assert!(updated_text.contains("src/auth/signin.rs"));
    assert!(!updated_text.contains("src/auth/login.rs\""));
    assert!(updated_text.contains("## Notes"));
}

#[test]
fn scenario_6_sync_owners_git_log_authors_map_and_codeowners() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("owners-app");
    fs::create_dir_all(repo.join("src/auth")).unwrap();
    fs::create_dir_all(repo.join("src/billing")).unwrap();
    fs::create_dir_all(repo.join(".github")).unwrap();
    fs::write(
        repo.join(".github/CODEOWNERS"),
        "/src/billing/ @acme/payments\n",
    )
    .unwrap();
    fs::create_dir_all(repo.join(".feature-map/features/auth")).unwrap();
    fs::create_dir_all(repo.join(".feature-map/features/billing")).unwrap();

    fs::write(
        repo.join(".feature-map/features/auth/auth.login.md"),
        "---\nid: auth.login\nname: Login\narea: auth\nstatus: unverified\nowner: unknown\npaths:\n  - prefix: \"src/auth/\"\nchecks: none\n---\n\nLogin.\n",
    )
    .unwrap();
    fs::write(
        repo.join(".feature-map/features/billing/billing.pay.md"),
        "---\nid: billing.pay\nname: Pay\narea: billing\nstatus: unverified\nowner: unknown\npaths:\n  - prefix: \"src/billing/\"\nchecks: none\n---\n\nPay.\n",
    )
    .unwrap();

    git(&repo, &["init", "-b", "main"]);
    fs::write(repo.join("src/auth/a.rs"), "// 1\n").unwrap();
    fs::write(repo.join("src/billing/b.rs"), "// 1\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "c1"]);

    // Second commit by Alice on auth
    fs::write(repo.join("src/auth/a.rs"), "// 2\n").unwrap();
    git(&repo, &["add", "src/auth/a.rs"]);
    git(&repo, &["commit", "-m", "c2"]);

    // Bot commit on auth must be ignored
    fs::write(repo.join("src/auth/a.rs"), "// 3\n").unwrap();
    git(&repo, &["add", "src/auth/a.rs"]);
    let st = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["commit", "-m", "bot bump"])
        .env("GIT_AUTHOR_NAME", "dependabot[bot]")
        .env(
            "GIT_AUTHOR_EMAIL",
            "dependabot[bot]@users.noreply.github.com",
        )
        .env("GIT_COMMITTER_NAME", "dependabot[bot]")
        .env(
            "GIT_COMMITTER_EMAIL",
            "dependabot[bot]@users.noreply.github.com",
        )
        .status()
        .unwrap();
    assert!(st.success());

    // Authors map maps alice@example.com -> alice-owner
    let authors_file = tmp.path().join("authors.json");
    fs::write(&authors_file, r#"{"alice@example.com": "alice-owner"}"#).unwrap();

    let (code, stdout, stderr) = run_cli(
        &repo,
        &[
            "sync-owners",
            "--authors-map",
            authors_file.to_str().unwrap(),
            "--apply",
            "--reindex",
            "--json",
        ],
    );
    assert_eq!(code, 0, "stderr={stderr}\nstdout={stdout}");
    let doc: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(doc["proposed_or_updated"], 2);

    let auth_rec =
        fs::read_to_string(repo.join(".feature-map/features/auth/auth.login.md")).unwrap();
    assert!(
        auth_rec.contains("owner: alice-owner"),
        "auth_rec={auth_rec}"
    );
    // billing only had 1 commit (< min_commits 2), so CODEOWNERS fallback `@acme/payments` -> `payments` wins!
    let bill_rec =
        fs::read_to_string(repo.join(".feature-map/features/billing/billing.pay.md")).unwrap();
    assert!(bill_rec.contains("owner: payments"), "bill_rec={bill_rec}");
}
