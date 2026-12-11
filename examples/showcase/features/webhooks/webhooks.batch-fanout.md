---
id: webhooks.batch-fanout
name: "High-Throughput Batch Webhooks"
area: webhooks
status: in-build
owner: noah
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
paths:
  - repo: meridian-workers
    prefix: "src/webhooks/batch/"
checks: none
depends_on:
  - webhooks.emit-event
runs_on:
  - service-webhook-dispatcher
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b39f39"
---

# High-Throughput Batch Webhooks

Coalesces bursty sync events into 1-second NDJSON batches for high-volume enterprise sinks.
