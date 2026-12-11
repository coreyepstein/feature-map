---
id: billing.dunning-recovery
name: "Failed Payment Dunning"
area: billing
status: live
owner: maya
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "job"
  - kind: job
    name: "billing-dunning-sweep"
paths:
  - repo: meridian-workers
    prefix: "src/billing/dunning/"
checks:
  - name: "billing-dunning-recovery-canary"
    run: "in meridian-workers: cargo test --test billing_dunning_recovery_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T07:55:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98413425"
depends_on:
  - billing.invoice-generation
  - webhooks.emit-event
runs_on:
  - service-billing-engine
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3ac2157"
---

# Failed Payment Dunning

Schedules smart card retry intervals, grace-period warnings, and soft-lock transitions for overdue invoices.
