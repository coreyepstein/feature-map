---
id: sync.workspace-fanout
name: "Multi-Region Shard Fan-Out"
area: sync
status: live
owner: lucas
primary_repo: meridian-sync
repos:
  - meridian-sync
surfaces:
  - "api"
paths:
  - repo: meridian-sync
    prefix: "src/fanout/"
checks:
  - name: "sync-workspace-fanout-canary"
    run: "in meridian-sync: cargo test --test sync_workspace_fanout_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T12:54:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-sync/actions/runs/98415754"
depends_on:
  - sync.delta-stream
runs_on:
  - service-sync-broker
  - infra-queue-nats
verified_at: "2026-12-10"
verified_commit: "meridian-sync@3ae2f36"
---

# Multi-Region Shard Fan-Out

Relays committed workspace deltas across regional sync brokers via NATS JetStream subjects.
