---
id: sync.e2e-encryption
name: "Envelope Payload Encryption"
area: sync
status: live
owner: devon
primary_repo: meridian-sync
repos:
  - meridian-sync
surfaces:
  - "api"
  - "sdk"
paths:
  - repo: meridian-sync
    prefix: "src/crypto/"
checks:
  - name: "sync-e2e-encryption-canary"
    run: "in meridian-sync: cargo test --test sync_e2e_encryption_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T16:22:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-sync/actions/runs/98416302"
depends_on: []
runs_on:
  - service-sync-broker
  - pkg-sdk-ts
verified_at: "2026-12-10"
verified_commit: "meridian-sync@3aeaaf2"
---

# Envelope Payload Encryption

Wraps workspace delta frames in authenticated AEAD envelopes before writing snapshots to object storage.
