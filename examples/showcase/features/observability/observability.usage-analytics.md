---
id: observability.usage-analytics
name: "Workspace Usage Analytics"
area: observability
status: live
owner: priya
primary_repo: meridian-web
repos:
  - meridian-web
surfaces:
  - "web"
  - kind: screen
    name: "/observability/usage"
paths:
  - repo: meridian-web
    prefix: "app/observability/usage/"
checks:
  - name: "observability-usage-analytics-canary"
    run: "in meridian-web: pnpm test:e2e -- tests/e2e/observability.usage-analytics.canary.spec.ts"
last_check:
  result: pass
  at: "2026-12-10T07:31:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-web/actions/runs/98428221"
depends_on:
  - billing.usage-ledger
  - observability.metric-ingest
runs_on:
  - app-meridian-console
  - db-clickhouse-telemetry
verified_at: "2026-12-10"
verified_commit: "meridian-web@3b92e2b"
---

# Workspace Usage Analytics

Correlates real-time API volume, sync throughput, and agent compute against billed ledger units.
