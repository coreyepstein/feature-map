---
id: sync.blob-chunking
name: "Content-Addressed Blob Sync"
area: sync
status: live
owner: lucas
primary_repo: meridian-sync
repos:
  - meridian-sync
surfaces:
  - "api"
  - kind: route
    name: "PUT /v1/sync/blobs/:sha256"
paths:
  - repo: meridian-sync
    prefix: "src/blobs/"
checks:
  - name: "sync-blob-chunking-canary"
    run: "in meridian-sync: cargo test --test sync_blob_chunking_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T13:01:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-sync/actions/runs/98415891"
depends_on:
  - auth.session-verify
runs_on:
  - service-sync-broker
  - db-object-artifacts
verified_at: "2026-12-10"
verified_commit: "meridian-sync@3ae4e25"
---

# Content-Addressed Blob Sync

Deduplicates binary attachments by BLAKE3 chunk hashes for fast resumable uploads and downloads.
