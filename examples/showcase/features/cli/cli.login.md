---
id: cli.login
name: "CLI Browser Login & Token Cache"
area: cli
status: live
owner: sam
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian login"
paths:
  - repo: meridian-cli
    prefix: "src/commands/login.rs"
checks:
  - name: "cli-login-canary"
    run: "in meridian-cli: cargo test --test cli_login_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T17:29:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-cli/actions/runs/98424659"
depends_on:
  - auth.device-flow
runs_on:
  - service-auth-gateway
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b609e5"
---

# CLI Browser Login & Token Cache

Runs OAuth device flow from the terminal and stores encrypted refresh credentials in the OS keychain.
