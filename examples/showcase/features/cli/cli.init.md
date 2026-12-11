---
id: cli.init
name: "Project Scaffold Wizard"
area: cli
status: live
owner: sam
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian init"
paths:
  - repo: meridian-cli
    prefix: "src/commands/init.rs"
checks:
  - name: "cli-init-canary"
    run: "in meridian-cli: cargo test --test cli_init_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T07:43:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-cli/actions/runs/98424933"
depends_on: []
runs_on:
  - pkg-sdk-ts
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b647c3"
---

# Project Scaffold Wizard

Detects framework conventions and writes a ready-to-deploy `meridian.json` config and SDK client.
