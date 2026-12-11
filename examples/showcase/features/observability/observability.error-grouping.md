---
id: observability.error-grouping
name: "Stacktrace Error Fingerprinting"
area: observability
status: live
owner: priya
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "GET /v1/telemetry/issues"
paths:
  - repo: meridian-workers
    prefix: "src/telemetry/errors/"
checks:
  - name: "observability-error-grouping-canary"
    run: "in meridian-workers: cargo test --test observability_error_grouping_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T14:56:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98427536"
depends_on:
  - observability.metric-ingest
runs_on:
  - service-telemetry-ingest
  - db-clickhouse-telemetry
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b89380"
---

# Stacktrace Error Fingerprinting

Symbolicates minified stack frames and groups recurring exceptions into actionable regression issues.
