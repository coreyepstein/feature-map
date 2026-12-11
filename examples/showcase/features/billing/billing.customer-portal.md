---
id: billing.customer-portal
name: "Self-Serve Billing Portal"
area: billing
status: live
owner: sam
primary_repo: meridian-web
repos:
  - meridian-web
surfaces:
  - "web"
  - kind: screen
    name: "/billing/portal"
paths:
  - repo: meridian-web
    prefix: "app/billing/portal/"
shared_paths:
  - repo: meridian-web
    prefix: "app/checkout/"
checks:
  - name: "billing-customer-portal-canary"
    run: "in meridian-web: pnpm test:e2e -- tests/e2e/billing.customer-portal.canary.spec.ts"
last_check:
  result: pass
  at: "2026-12-10T11:23:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-web/actions/runs/98413973"
depends_on:
  - billing.subscription-lifecycle
  - billing.invoice-generation
runs_on:
  - app-meridian-console
  - service-billing-engine
verified_at: "2026-12-10"
verified_commit: "meridian-web@3ac9d13"
---

# Self-Serve Billing Portal

Lets workspace admins update cards, download historical PDFs, and compare plan pricing in real time.
