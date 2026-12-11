---
id: sync.presence-channels
name: "Live Presence & Cursors"
area: sync
status: live
owner: sam
primary_repo: meridian-sync
repos:
  - meridian-sync
  - meridian-sdk
surfaces:
  - "api"
  - "sdk"
  - "web"
paths:
  - repo: meridian-sync
    prefix: "src/presence/"
shared_paths:
  - repo: meridian-sync
    prefix: "src/stream/"
checks:
  - name: "sync-presence-channels-canary"
    run: "in meridian-sync: cargo test --test sync_presence_channels_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T11:47:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-sync/actions/runs/98415617"
depends_on:
  - sync.delta-stream
runs_on:
  - service-sync-broker
  - db-redis-sessions
verified_at: "2026-12-10"
verified_commit: "meridian-sync@3ae1047"
---

# Live Presence & Cursors

Broadcasts ephemeral collaborator cursors, active rooms, and typing indicators with sub-50ms fan-out.
