---
id: webhooks.delivery-logs
name: "Live Delivery Attempt Logs"
area: webhooks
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
    name: "/webhooks/deliveries"
paths:
  - repo: meridian-web
    prefix: "app/webhooks/logs/"
checks:
  - name: "webhooks-delivery-logs-canary"
    run: "in meridian-web: pnpm test:e2e -- tests/e2e/webhooks.delivery-logs.canary.spec.ts"
last_check:
  result: pass
  at: "2026-12-10T15:27:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-web/actions/runs/98421097"
depends_on:
  - webhooks.emit-event
runs_on:
  - app-meridian-console
  - db-clickhouse-telemetry
verified_at: "2026-12-10"
verified_commit: "meridian-web@3b2e59f"
---

# Live Delivery Attempt Logs

Streams delivery latency, status codes, and sanitized response headers into a searchable console table.
