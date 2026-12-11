---
id: observability.profiling-flamegraph
name: "Continuous CPU Flamegraphs"
area: observability
status: unverified
owner: unknown
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "web"
  - "api"
paths:
  - repo: meridian-workers
    prefix: "src/telemetry/profiles/"
checks: none
depends_on:
  - observability.metric-ingest
runs_on:
  - service-telemetry-ingest
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b9e7c5"
---

# Continuous CPU Flamegraphs

Collects low-overhead eBPF stack samples from Rust services to pinpoint hot loops in production.

## Checks and tests

Checked `meridian-workers` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
