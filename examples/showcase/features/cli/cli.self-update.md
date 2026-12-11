---
id: cli.self-update
name: "Signed CLI Self-Updater"
area: cli
status: unverified
owner: sam
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian upgrade"
paths:
  - repo: meridian-cli
    prefix: "src/commands/upgrade.rs"
checks: none
depends_on: []
runs_on:
  - infra-edge-cdn
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b7d9e6"
---

# Signed CLI Self-Updater

Downloads SHA-256 verified release binaries from the edge CDN and atomically replaces the running executable.

## Checks and tests

Checked `meridian-cli` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
