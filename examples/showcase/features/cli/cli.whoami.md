---
id: cli.whoami
name: "Active Identity & Workspace Check"
area: cli
status: live
owner: sam
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian whoami"
paths:
  - repo: meridian-cli
    prefix: "src/commands/whoami.rs"
shared_paths:
  - repo: meridian-cli
    prefix: "src/commands/login.rs"
checks:
  - name: "cli-whoami-canary"
    run: "in meridian-cli: cargo test --test cli_whoami_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T06:36:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-cli/actions/runs/98424796"
depends_on:
  - auth.session-verify
runs_on:
  - service-auth-gateway
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b628d4"
---

# Active Identity & Workspace Check

Prints active account, workspace slug, token expiry, and API endpoint latency.
