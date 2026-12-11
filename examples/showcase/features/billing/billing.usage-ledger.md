---
id: billing.usage-ledger
name: "Metered Usage Ledger"
area: billing
status: live
owner: maya
primary_repo: meridian-workers
repos:
  - meridian-workers
  - meridian-api
surfaces:
  - "api"
  - "job"
  - kind: route
    name: "GET /v1/billing/usage"
paths:
  - repo: meridian-workers
    prefix: "src/billing/meter_rollup/"
  - repo: meridian-api
    prefix: "src/billing/ledger/"
checks:
  - name: "billing-usage-ledger-canary"
    run: "in meridian-workers: cargo test --test billing_usage_ledger_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T15:27:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98412877"
depends_on: []
runs_on:
  - service-billing-engine
  - db-postgres-primary
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3aba59b"
---

# Metered Usage Ledger

Aggregates idempotent compute, sync bandwidth, and agent token usage events into immutable hourly billing ledger rows.
