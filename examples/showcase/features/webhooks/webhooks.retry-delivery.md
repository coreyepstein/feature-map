---
id: webhooks.retry-delivery
name: "Exponential Retry Delivery"
area: webhooks
status: unverified
owner: noah
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "job"
  - kind: job
    name: "webhook-retry-dispatcher"
paths:
  - repo: meridian-workers
    prefix: "src/webhooks/retry/"
checks:
  - name: "webhook-retry-backoff-canary"
    run: "in meridian-workers: cargo test --test webhook_retry_canary -- --ignored"
last_check:
  result: fail
  at: "2026-12-10T14:22:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98412031"
depends_on:
  - webhooks.emit-event
  - webhooks.circuit-breaker
runs_on:
  - service-webhook-dispatcher
  - infra-queue-nats
  - db-redis-sessions
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b20d16"
---

# Exponential Retry Delivery

Retries non-2xx customer webhook deliveries with jittered exponential backoff up to 24 hours; currently failing timeout-window canary.

## Latest incident note

Canary run `98412031` reported timeout regression against live staging cluster. Investigation active.
