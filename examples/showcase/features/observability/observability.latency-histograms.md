---
id: observability.latency-histograms
name: "P50/P95/P99 Latency Histograms"
area: observability
status: live
owner: priya
primary_repo: meridian-web
repos:
  - meridian-web
surfaces:
  - "web"
  - kind: screen
    name: "/observability/latency"
paths:
  - repo: meridian-web
    prefix: "app/observability/latency/"
shared_paths:
  - repo: meridian-web
    prefix: "app/observability/traces/"
checks:
  - name: "observability-latency-histograms-canary"
    run: "in meridian-web: pnpm test:e2e -- tests/e2e/observability.latency-histograms.canary.spec.ts"
last_check:
  result: pass
  at: "2026-12-10T13:49:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-web/actions/runs/98427399"
depends_on:
  - observability.metric-ingest
runs_on:
  - app-meridian-console
  - db-clickhouse-telemetry
verified_at: "2026-12-10"
verified_commit: "meridian-web@3b87491"
---

# P50/P95/P99 Latency Histograms

Computes exact t-digest latency percentiles per route, region, and deployment SHA.
