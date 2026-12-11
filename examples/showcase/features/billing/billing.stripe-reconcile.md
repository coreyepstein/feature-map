---
id: billing.stripe-reconcile
name: "Payment Processor Reconciliation"
area: billing
status: unverified
owner: maya
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "job"
  - kind: job
    name: "nightly-stripe-reconcile"
paths:
  - repo: meridian-workers
    prefix: "src/billing/reconcile/"
checks: none
depends_on:
  - billing.invoice-generation
runs_on:
  - service-billing-engine
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3acf9e0"
---

# Payment Processor Reconciliation

Nightly ledger audit comparing local invoice states against external payment processor payouts.

## Checks and tests

Checked `meridian-workers` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
