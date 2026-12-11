---
id: sync.branch-preview
name: "Ephemeral Sync State Branches"
area: sync
status: in-build
owner: lucas
primary_repo: meridian-sync
repos:
  - meridian-sync
surfaces:
  - "api"
  - "sdk"
paths:
  - repo: meridian-sync
    prefix: "src/branches/"
checks: none
depends_on:
  - sync.snapshot-compaction
runs_on:
  - service-sync-broker
verified_at: "2026-12-10"
verified_commit: "meridian-sync@3af459d"
---

# Ephemeral Sync State Branches

Forks copy-on-write workspace state trees so agent sandboxes can test edits before merging back.
