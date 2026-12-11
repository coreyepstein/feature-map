---
id: sync.offline-queue
name: "SDK Offline Mutation Queue"
area: sync
status: live
owner: lucas
primary_repo: meridian-sdk
repos:
  - meridian-sdk
surfaces:
  - "sdk"
  - "web"
paths:
  - repo: meridian-sdk
    prefix: "packages/ts/src/sync/offline_queue.ts"
checks:
  - name: "sync-offline-queue-canary"
    run: "in meridian-sdk: pnpm test:e2e -- tests/e2e/sync.offline-queue.canary.spec.ts"
last_check:
  result: pass
  at: "2026-12-10T09:33:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-sdk/actions/runs/98415343"
depends_on:
  - sync.delta-stream
runs_on:
  - pkg-sdk-ts
  - service-sync-broker
verified_at: "2026-12-10"
verified_commit: "meridian-sdk@3add269"
---

# SDK Offline Mutation Queue

Persists optimistic local edits to IndexedDB while disconnected and flushes ordered batches on reconnect.
