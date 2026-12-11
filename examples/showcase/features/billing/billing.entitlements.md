---
id: billing.entitlements
name: "Plan Entitlement Evaluator"
area: billing
status: live
owner: maya
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - kind: route
    name: "GET /v1/orgs/:id/entitlements"
paths:
  - repo: meridian-api
    prefix: "src/billing/entitlements/"
checks:
  - name: "billing-entitlements-canary"
    run: "in meridian-api: cargo test --test billing_entitlements_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T17:41:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98413151"
depends_on:
  - billing.plan-catalog
runs_on:
  - service-billing-engine
verified_at: "2026-12-10"
verified_commit: "meridian-api@3abe379"
---

# Plan Entitlement Evaluator

Resolves active feature quotas, seat ceilings, and concurrency caps for every workspace tier.
