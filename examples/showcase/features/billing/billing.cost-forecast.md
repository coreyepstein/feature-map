---
id: billing.cost-forecast
name: "End-of-Month Spend Forecast"
area: billing
status: unverified
owner: unknown
primary_repo: meridian-web
repos:
  - meridian-web
surfaces:
  - "web"
  - kind: screen
    name: "/billing/forecast"
paths:
  - repo: meridian-web
    prefix: "app/billing/forecast/"
checks: none
depends_on: []
runs_on:
  - app-meridian-console
verified_at: "2026-12-10"
verified_commit: "meridian-web@3ad18cf"
---

# End-of-Month Spend Forecast

Projects month-end bill totals from 7-day rolling usage velocity inside the billing dashboard.

## Checks and tests

Checked `meridian-web` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
