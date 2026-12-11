---
id: webhooks.local-tunnel
name: "Local Dev Webhook Relay"
area: webhooks
status: unverified
owner: noah
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
  - "cli"
paths:
  - repo: meridian-workers
    prefix: "src/webhooks/tunnel/"
checks: none
depends_on:
  - webhooks.emit-event
runs_on:
  - service-webhook-dispatcher
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b3615b"
---

# Local Dev Webhook Relay

Forwards staging webhook events over WebSocket directly to `meridian webhooks listen` on a developer laptop.

## Checks and tests

Checked `meridian-workers` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
