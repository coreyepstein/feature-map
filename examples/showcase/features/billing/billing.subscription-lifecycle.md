---
id: billing.subscription-lifecycle
name: "Subscription Lifecycle Engine"
area: billing
status: live
owner: maya
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - "web"
  - kind: route
    name: "PATCH /v1/subscriptions/:id"
paths:
  - repo: meridian-api
    prefix: "src/billing/subscriptions/"
checks:
  - name: "billing-subscription-lifecycle-canary"
    run: "in meridian-api: cargo test --test billing_subscription_lifecycle_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T14:20:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98412740"
depends_on:
  - billing.checkout
  - billing.entitlements
runs_on:
  - service-billing-engine
  - db-postgres-primary
verified_at: "2026-12-10"
verified_commit: "meridian-api@3ab86ac"
---

# Subscription Lifecycle Engine

Handles upgrades, downgrades, proration math, trial expirations, and end-of-period cancellations atomically.
