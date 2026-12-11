---
id: webhooks.dedupe-guard
name: "Idempotent Event Deduplicator"
area: webhooks
status: unverified
owner: noah
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
paths:
  - repo: meridian-workers
    prefix: "src/webhooks/dedupe/"
checks:
  - name: "webhooks-dedupe-guard-canary"
    run: "in meridian-workers: cargo test --test webhooks_dedupe_guard_canary -- --ignored"
depends_on:
  - webhooks.emit-event
runs_on:
  - service-webhook-dispatcher
  - db-redis-sessions
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b3237d"
---

# Idempotent Event Deduplicator

Suppresses duplicate outbound dispatches using 24-hour Redis idempotency keys per endpoint.
