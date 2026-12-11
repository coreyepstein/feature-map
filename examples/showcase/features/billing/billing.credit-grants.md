---
id: billing.credit-grants
name: "Prepaid Credit Balance"
area: billing
status: unverified
owner: maya
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - kind: route
    name: "GET /v1/billing/credits"
paths:
  - repo: meridian-api
    prefix: "src/billing/credits/"
checks:
  - name: "billing-credit-grants-canary"
    run: "in meridian-api: cargo test --test billing_credit_grants_canary -- --ignored"
depends_on:
  - billing.usage-ledger
runs_on:
  - service-billing-engine
verified_at: "2026-12-10"
verified_commit: "meridian-api@3acdaf1"
---

# Prepaid Credit Balance

Draws down prepaid enterprise commitments FIFO before charging overage usage to the card on file.
