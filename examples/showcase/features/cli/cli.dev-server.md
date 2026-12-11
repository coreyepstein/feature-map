---
id: cli.dev-server
name: "Local Edge Dev Emulator"
area: cli
status: live
owner: sam
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian dev"
paths:
  - repo: meridian-cli
    prefix: "src/commands/dev.rs"
checks:
  - name: "cli-dev-server-canary"
    run: "in meridian-cli: cargo test --test cli_dev_server_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T08:50:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-cli/actions/runs/98425070"
depends_on:
  - sync.delta-stream
runs_on:
  - pkg-sdk-ts
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b666b2"
---

# Local Edge Dev Emulator

Emulates edge routing, local WebSocket sync, and hot-reload workers on localhost with zero cloud roundtrips.
