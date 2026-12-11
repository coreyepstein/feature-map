---
id: webhooks.emit-event
name: "Domain Event Emission"
area: webhooks
status: live
owner: noah
primary_repo: meridian-workers
repos:
  - meridian-workers
  - meridian-api
surfaces:
  - "api"
  - kind: route
    name: "POST /v1/events/emit"
paths:
  - repo: meridian-workers
    prefix: "src/webhooks/emit/"
  - repo: meridian-api
    prefix: "src/events/emitter.rs"
checks:
  - name: "webhooks-emit-event-canary"
    run: "in meridian-workers: cargo test --test webhooks_emit_event_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T07:31:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98420001"
depends_on:
  - webhooks.hmac-signing
runs_on:
  - service-webhook-dispatcher
  - infra-queue-nats
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b1ee27"
---

# Domain Event Emission

Publishes versioned domain events onto JetStream topics with idempotency keys and schema validation.
