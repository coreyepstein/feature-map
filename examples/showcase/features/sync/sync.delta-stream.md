---
id: sync.delta-stream
name: "WebSocket Delta Streaming"
area: sync
status: live
owner: lucas
primary_repo: meridian-sync
repos:
  - meridian-sync
  - meridian-sdk
surfaces:
  - "api"
  - "sdk"
  - kind: route
    name: "WS /v1/sync/stream"
paths:
  - repo: meridian-sync
    prefix: "src/stream/"
  - repo: meridian-sdk
    prefix: "packages/ts/src/sync/stream.ts"
checks:
  - name: "sync-delta-stream-canary"
    run: "in meridian-sync: cargo test --test sync_delta_stream_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T06:12:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-sync/actions/runs/98414932"
depends_on:
  - auth.session-verify
runs_on:
  - service-sync-broker
  - db-redis-sessions
verified_at: "2026-12-10"
verified_commit: "meridian-sync@3ad759c"
---

# WebSocket Delta Streaming

Streams compressed binary CRDT frames over persistent multiplexed WebSockets with automatic reconnect resume.
