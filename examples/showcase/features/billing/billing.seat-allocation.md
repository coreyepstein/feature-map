---
id: billing.seat-allocation
name: "True-Up Seat Allocation"
area: billing
status: live
owner: sam
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - "web"
  - kind: route
    name: "PUT /v1/billing/seats"
paths:
  - repo: meridian-api
    prefix: "src/billing/seats/"
checks:
  - name: "billing-seat-allocation-canary"
    run: "in meridian-api: cargo test --test billing_seat_allocation_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T08:02:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98413562"
depends_on:
  - billing.subscription-lifecycle
runs_on:
  - service-billing-engine
verified_at: "2026-12-10"
verified_commit: "meridian-api@3ac4046"
---

# True-Up Seat Allocation

Synchronizes active member counts with billed seat quantities and flags pending mid-cycle additions.
