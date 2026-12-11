---
id: webhooks.dead-letter-vault
name: "Dead-Letter Payload Vault"
area: webhooks
status: live
owner: noah
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
  - kind: route
    name: "GET /v1/webhooks/dlq"
paths:
  - repo: meridian-workers
    prefix: "src/webhooks/dlq/"
checks:
  - name: "webhooks-dead-letter-vault-canary"
    run: "in meridian-workers: cargo test --test webhooks_dead_letter_vault_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T12:06:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98420686"
depends_on:
  - webhooks.retry-delivery
runs_on:
  - service-webhook-dispatcher
  - db-object-artifacts
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b288d2"
---

# Dead-Letter Payload Vault

Archives exhausted webhook deliveries for 30 days in compressed object storage with full HTTP response traces.
