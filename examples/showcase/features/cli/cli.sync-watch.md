---
id: cli.sync-watch
name: "CLI Workspace Sync Daemon"
area: cli
status: live
owner: lucas
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian sync watch"
paths:
  - repo: meridian-cli
    prefix: "src/commands/sync.rs"
checks:
  - name: "cli-sync-watch-canary"
    run: "in meridian-cli: cargo test --test cli_sync_watch_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T14:32:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-cli/actions/runs/98425892"
depends_on:
  - sync.delta-stream
  - sync.checkpoint-cursor
runs_on:
  - service-sync-broker
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b7204c"
---

# CLI Workspace Sync Daemon

Runs a lightweight background file watcher that streams local workspace changes into Meridian Sync.
