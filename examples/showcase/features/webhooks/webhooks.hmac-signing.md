---
id: webhooks.hmac-signing
name: "HMAC-SHA256 Payload Signing"
area: webhooks
status: live
owner: noah
primary_repo: meridian-workers
repos:
  - meridian-workers
  - meridian-sdk
surfaces:
  - "api"
  - "sdk"
paths:
  - repo: meridian-workers
    prefix: "src/webhooks/signing/"
  - repo: meridian-sdk
    prefix: "packages/ts/src/webhooks/verify.ts"
checks:
  - name: "webhooks-hmac-signing-canary"
    run: "in meridian-workers: cargo test --test webhooks_hmac_signing_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T09:45:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98420275"
depends_on: []
runs_on:
  - service-webhook-dispatcher
  - pkg-sdk-ts
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b22c05"
---

# HMAC-SHA256 Payload Signing

Signs every outbound delivery with timestamped dual-secret HMAC headers for zero-downtime key rotation.
