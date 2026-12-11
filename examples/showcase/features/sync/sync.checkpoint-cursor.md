---
id: sync.checkpoint-cursor
name: "Durable Checkpoint Cursors"
area: sync
status: live
owner: lucas
primary_repo: meridian-sync
repos:
  - meridian-sync
surfaces:
  - "api"
  - kind: route
    name: "GET /v1/sync/cursor"
paths:
  - repo: meridian-sync
    prefix: "src/cursors/"
checks:
  - name: "sync-checkpoint-cursor-canary"
    run: "in meridian-sync: cargo test --test sync_checkpoint_cursor_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T14:08:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-sync/actions/runs/98416028"
depends_on:
  - sync.snapshot-compaction
runs_on:
  - service-sync-broker
  - db-redis-sessions
verified_at: "2026-12-10"
verified_commit: "meridian-sync@3ae6d14"
---

# Durable Checkpoint Cursors

Tracks per-device sync watermarks so clients fetch only unseen deltas after sleep or crash.
