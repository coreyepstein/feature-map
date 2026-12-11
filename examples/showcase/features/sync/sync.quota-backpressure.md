---
id: sync.quota-backpressure
name: "Adaptive Stream Backpressure"
area: sync
status: unverified
owner: unknown
primary_repo: meridian-sync
repos:
  - meridian-sync
surfaces:
  - "api"
paths:
  - repo: meridian-sync
    prefix: "src/backpressure/"
checks: none
depends_on:
  - sync.delta-stream
runs_on:
  - service-sync-broker
verified_at: "2026-12-10"
verified_commit: "meridian-sync@3af26ae"
---

# Adaptive Stream Backpressure

Sheds slow consumers gracefully and coalesces bursty writes when outbound socket buffers saturate.

## Checks and tests

Checked `meridian-sync` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
