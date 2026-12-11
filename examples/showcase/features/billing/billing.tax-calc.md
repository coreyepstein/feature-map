---
id: billing.tax-calc
name: "Automated Tax Calculation"
area: billing
status: live
owner: maya
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - kind: route
    name: "POST /v1/billing/tax-preview"
paths:
  - repo: meridian-api
    prefix: "src/billing/tax/"
checks:
  - name: "billing-tax-calc-canary"
    run: "in meridian-api: cargo test --test billing_tax_calc_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T13:13:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98412603"
depends_on: []
runs_on:
  - service-billing-engine
verified_at: "2026-12-10"
verified_commit: "meridian-api@3ab67bd"
---

# Automated Tax Calculation

Computes VAT, GST, and US state sales tax rates per billing address and validates EU reverse-charge IDs.
