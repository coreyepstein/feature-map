---
id: deploy.cron-functions
name: "Edge Cron Scheduled Functions"
area: deploy
status: unverified
owner: unknown
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "job"
paths:
  - repo: meridian-workers
    prefix: "src/deploy/crons/"
checks: none
depends_on:
  - deploy.edge-publish
runs_on:
  - service-deploy-router
  - infra-queue-nats
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b5ad18"
---

# Edge Cron Scheduled Functions

Invokes customer-defined HTTP endpoints on declarative cron schedules with automatic overlap guards.

## Checks and tests

Checked `meridian-workers` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
