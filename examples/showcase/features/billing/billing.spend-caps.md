---
id: billing.spend-caps
name: "Hard & Soft Spend Caps"
area: billing
status: live
owner: maya
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "PUT /v1/billing/spend-cap"
paths:
  - repo: meridian-api
    prefix: "src/billing/spend_caps/"
checks:
  - name: "billing-spend-caps-canary"
    run: "in meridian-api: cargo test --test billing_spend_caps_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T09:09:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98413699"
depends_on:
  - billing.usage-ledger
runs_on:
  - service-billing-engine
  - db-postgres-primary
verified_at: "2026-12-10"
verified_commit: "meridian-api@3ac5f35"
---

# Hard & Soft Spend Caps

Triggers 80% email/webhook warnings and pauses metered overages when a workspace hits its configured ceiling.
