---
id: sync.schema-migrations
name: "Zero-Downtime Wire Schema Upgrade"
area: sync
status: unverified
owner: lucas
primary_repo: meridian-sync
repos:
  - meridian-sync
surfaces:
  - "api"
paths:
  - repo: meridian-sync
    prefix: "src/wire/negotiate.rs"
checks: none
depends_on:
  - sync.delta-stream
runs_on:
  - service-sync-broker
verified_at: "2026-12-10"
verified_commit: "meridian-sync@3af07bf"
---

# Zero-Downtime Wire Schema Upgrade

Negotiates protocol capabilities during WebSocket handshake so old SDKs interoperate during rolling upgrades.

## Checks and tests

Checked `meridian-sync` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
