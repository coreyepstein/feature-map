---
id: sync.replay-inspector
name: "Sync History Time-Travel"
area: sync
status: unverified
owner: lucas
primary_repo: meridian-sync
repos:
  - meridian-sync
surfaces:
  - "api"
  - kind: route
    name: "GET /v1/sync/history/:doc_id"
paths:
  - repo: meridian-sync
    prefix: "src/replay/"
checks:
  - name: "sync-replay-inspector-canary"
    run: "in meridian-sync: cargo test --test sync_replay_inspector_canary -- --ignored"
depends_on:
  - sync.snapshot-compaction
runs_on:
  - service-sync-broker
  - db-object-artifacts
verified_at: "2026-12-10"
verified_commit: "meridian-sync@3aec9e1"
---

# Sync History Time-Travel

Reconstructs any historical document revision by replaying compacted snapshots plus incremental deltas.
