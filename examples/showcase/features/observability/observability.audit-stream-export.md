---
id: observability.audit-stream-export
name: "SIEM Audit Log Streaming"
area: observability
status: unverified
owner: unknown
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "job"
paths:
  - repo: meridian-workers
    prefix: "src/telemetry/siem_export/"
checks: none
depends_on:
  - observability.log-search
runs_on:
  - service-telemetry-ingest
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b9c8d6"
---

# SIEM Audit Log Streaming

Ships structured security and access events continuously to customer Datadog, Splunk, or S3 sinks.

## Checks and tests

Checked `meridian-workers` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
