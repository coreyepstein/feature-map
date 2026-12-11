---
id: sync.snapshot-compaction
name: "Log & Snapshot Compaction"
area: sync
status: live
owner: lucas
primary_repo: meridian-sync
repos:
  - meridian-sync
surfaces:
  - "job"
  - kind: job
    name: "sync-snapshot-compact"
paths:
  - repo: meridian-sync
    prefix: "src/compaction/"
checks:
  - name: "sync-snapshot-compaction-canary"
    run: "in meridian-sync: cargo test --test sync_snapshot_compaction_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T10:40:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-sync/actions/runs/98415480"
depends_on:
  - sync.vector-clocks
runs_on:
  - service-sync-broker
  - db-object-artifacts
verified_at: "2026-12-10"
verified_commit: "meridian-sync@3adf158"
---

# Log & Snapshot Compaction

Rolls up long delta logs into checksummed zstd snapshots so cold clients bootstrap in milliseconds.
