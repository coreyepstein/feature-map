---
id: webhooks.dead-letter-replay
name: "Bulk Dead-Letter Replay"
area: webhooks
status: live
owner: noah
primary_repo: meridian-workers
repos:
  - meridian-workers
  - meridian-web
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "POST /v1/webhooks/dlq/replay"
paths:
  - repo: meridian-workers
    prefix: "src/webhooks/replay/"
checks:
  - name: "webhooks-dead-letter-replay-canary"
    run: "in meridian-workers: cargo test --test webhooks_dead_letter_replay_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T13:13:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98420823"
depends_on:
  - webhooks.dead-letter-vault
  - webhooks.endpoint-crud
runs_on:
  - service-webhook-dispatcher
  - infra-queue-nats
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b2a7c1"
---

# Bulk Dead-Letter Replay

Re-enqueues filtered time ranges of failed deliveries once a customer's receiving server recovers.
