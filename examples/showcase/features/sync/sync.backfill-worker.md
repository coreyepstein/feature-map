---
id: sync.backfill-worker
name: "Bulk Workspace Backfill"
area: sync
status: unverified
owner: lucas
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "job"
  - kind: job
    name: "sync-workspace-backfill"
paths:
  - repo: meridian-workers
    prefix: "src/sync/backfill/"
checks:
  - name: "sync-backfill-worker-canary"
    run: "in meridian-workers: cargo test --test sync_backfill_worker_canary -- --ignored"
depends_on:
  - sync.blob-chunking
runs_on:
  - service-sync-broker
  - infra-queue-nats
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3aee8d0"
---

# Bulk Workspace Backfill

Imports external Git repositories or archive bundles into Meridian sync streams without blocking live clients.
