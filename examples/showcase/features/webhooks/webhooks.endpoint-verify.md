---
id: webhooks.endpoint-verify
name: "Endpoint Challenge Handshake"
area: webhooks
status: unverified
owner: unknown
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
  - kind: route
    name: "POST /v1/webhooks/endpoints/:id/ping"
paths:
  - repo: meridian-workers
    prefix: "src/webhooks/challenge/"
checks: none
depends_on:
  - webhooks.hmac-signing
runs_on:
  - service-webhook-dispatcher
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b3048e"
---

# Endpoint Challenge Handshake

Sends a signed ping probe to confirm TLS validity and endpoint ownership before enabling live traffic.

## Checks and tests

Checked `meridian-workers` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
