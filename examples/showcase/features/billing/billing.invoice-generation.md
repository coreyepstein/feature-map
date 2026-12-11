---
id: billing.invoice-generation
name: "PDF Invoice Generation"
area: billing
status: live
owner: maya
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "GET /v1/billing/invoices/:id.pdf"
paths:
  - repo: meridian-workers
    prefix: "src/billing/invoices/"
checks:
  - name: "billing-invoice-generation-canary"
    run: "in meridian-workers: cargo test --test billing_invoice_generation_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T16:34:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98413014"
depends_on:
  - billing.usage-ledger
  - billing.tax-calc
runs_on:
  - service-billing-engine
  - db-postgres-primary
  - db-object-artifacts
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3abc48a"
---

# PDF Invoice Generation

Renders finalized monthly invoices with line-item usage breakdowns and archives signed PDFs to object storage.
