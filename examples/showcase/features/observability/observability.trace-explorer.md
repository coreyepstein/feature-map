---
id: observability.trace-explorer
name: "Distributed Trace Explorer"
area: observability
status: live
owner: priya
primary_repo: meridian-web
repos:
  - meridian-web
  - meridian-workers
surfaces:
  - "web"
  - "api"
  - kind: screen
    name: "/observability/traces"
paths:
  - repo: meridian-web
    prefix: "app/observability/traces/"
checks:
  - name: "observability-trace-explorer-canary"
    run: "in meridian-web: pnpm test:e2e -- tests/e2e/observability.trace-explorer.canary.spec.ts"
last_check:
  result: pass
  at: "2026-12-10T10:28:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-web/actions/runs/98426988"
depends_on:
  - observability.metric-ingest
runs_on:
  - app-meridian-console
  - db-clickhouse-telemetry
verified_at: "2026-12-10"
verified_commit: "meridian-web@3b817c4"
---

# Distributed Trace Explorer

Visualizes end-to-end OpenTelemetry waterfalls spanning edge PoPs, Rust services, and agent microVMs.
