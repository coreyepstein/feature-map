---
id: observability.synthetic-regions
name: "Multi-Region Probe Expansion"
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
    prefix: "src/telemetry/probes/"
checks: none
depends_on:
  - observability.canary-scheduler
runs_on:
  - job-canary-runner
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3ba06b4"
---

# Multi-Region Probe Expansion

Extends synthetic feature canaries from us-east-1 into eu-central-1 and ap-northeast-1 edge nodes.

## Checks and tests

Checked `meridian-workers` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
