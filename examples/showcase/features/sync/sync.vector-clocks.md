---
id: sync.vector-clocks
name: "Hybrid Vector Clock Engine"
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
    prefix: "src/crdt/clock/"
checks:
  - name: "sync-vector-clocks-canary"
    run: "in meridian-sync: cargo test --test sync_vector_clocks_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T08:26:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-sync/actions/runs/98415206"
depends_on: []
runs_on:
  - service-sync-broker
verified_at: "2026-12-10"
verified_commit: "meridian-sync@3adb37a"
---

# Hybrid Vector Clock Engine

Tracks causal ordering across offline laptops, edge workers, and server mutations without wall-clock drift.
