---
id: sync.selective-pinning
name: "Prefix-Scoped Folder Pinning"
area: sync
status: unverified
owner: unknown
primary_repo: meridian-sync
repos:
  - meridian-sync
surfaces:
  - "cli"
  - "sdk"
  - kind: route
    name: "POST /v1/sync/pins"
paths:
  - repo: meridian-sync
    prefix: "src/pinning/"
checks: none
depends_on:
  - sync.checkpoint-cursor
runs_on:
  - service-sync-broker
verified_at: "2026-12-10"
verified_commit: "meridian-sync@3ae8c03"
---

# Prefix-Scoped Folder Pinning

Allows clients to hydrate only selected workspace prefixes locally while streaming the rest on demand.

## Checks and tests

Checked `meridian-sync` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
