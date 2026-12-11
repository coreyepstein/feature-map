---
id: billing.plan-catalog
name: "Pricing Plan Catalog"
area: billing
status: unverified
owner: maya
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - "web"
  - kind: route
    name: "GET /v1/billing/plans"
paths:
  - repo: meridian-api
    prefix: "src/billing/catalog/"
checks: none
depends_on: []
runs_on:
  - service-billing-engine
verified_at: "2026-12-10"
verified_commit: "meridian-api@3ac0268"
---

# Pricing Plan Catalog

Serves versioned Starter, Pro, and Enterprise SKUs with tiered overage schedules and annual discounts.

## Checks and tests

Checked `meridian-api` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
