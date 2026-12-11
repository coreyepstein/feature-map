---
id: billing.refund-processing
name: "Automated Refund & Credit Notes"
area: billing
status: live
owner: maya
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - kind: route
    name: "POST /v1/billing/refunds"
paths:
  - repo: meridian-api
    prefix: "src/billing/refunds/"
checks:
  - name: "billing-refund-processing-canary"
    run: "in meridian-api: cargo test --test billing_refund_processing_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T10:16:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98413836"
depends_on:
  - billing.invoice-generation
runs_on:
  - service-billing-engine
  - db-postgres-primary
verified_at: "2026-12-10"
verified_commit: "meridian-api@3ac7e24"
---

# Automated Refund & Credit Notes

Issues full or partial payment refunds and writes balancing negative entries into the revenue ledger.
