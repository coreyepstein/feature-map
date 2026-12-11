---
id: sync.conflict-resolve
name: "CRDT Conflict Resolver"
area: sync
status: unverified
owner: lucas
primary_repo: meridian-sync
repos:
  - meridian-sync
  - meridian-workers
surfaces:
  - "api"
  - kind: route
    name: "POST /v1/sync/resolve"
paths:
  - repo: meridian-sync
    prefix: "src/crdt/resolve/"
checks:
  - name: "sync-concurrent-merge-canary"
    run: "in meridian-workers: cargo test --test sync_conflict_canary -- --ignored"
last_check:
  result: fail
  at: "2026-12-10T14:22:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98412031"
depends_on:
  - sync.vector-clocks
  - sync.delta-stream
runs_on:
  - service-sync-broker
  - db-object-artifacts
verified_at: "2026-12-10"
verified_commit: "meridian-sync@3ad948b"
---

# CRDT Conflict Resolver

Reconciles concurrent offline mutations using causal hybrid logical clocks and deterministic tie-breaking; currently failing partition-recovery canary.

## Latest incident note

Canary run `98412031` reported timeout regression against live staging cluster. Investigation active.
