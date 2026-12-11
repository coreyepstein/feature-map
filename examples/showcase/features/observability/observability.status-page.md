---
id: observability.status-page
name: "Public Live Status Page"
area: observability
status: live
owner: priya
primary_repo: meridian-web
repos:
  - meridian-web
surfaces:
  - "web"
  - kind: screen
    name: "/status"
paths:
  - repo: meridian-web
    prefix: "app/status/"
checks:
  - name: "observability-status-page-canary"
    run: "in meridian-web: pnpm test:e2e -- tests/e2e/observability.status-page.canary.spec.ts"
last_check:
  result: pass
  at: "2026-12-10T08:38:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-web/actions/runs/98428358"
depends_on:
  - observability.canary-scheduler
runs_on:
  - infra-edge-cdn
  - db-clickhouse-telemetry
verified_at: "2026-12-10"
verified_commit: "meridian-web@3b94d1a"
---

# Public Live Status Page

Displays 90-day uptime bars and live incident banners driven directly from synthetic canary probes.
