---
id: webhooks.payload-transforms
name: "Edge Payload Redaction & Mapping"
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
    prefix: "src/webhooks/transforms/"
checks:
  - name: "webhooks-payload-transforms-canary"
    run: "in meridian-workers: cargo test --test webhooks_payload_transforms_canary -- --ignored"
depends_on:
  - webhooks.emit-event
runs_on:
  - service-webhook-dispatcher
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b3426c"
---

# Edge Payload Redaction & Mapping

Applies lightweight template transforms to format events for Slack, Discord, and PagerDuty receivers.
