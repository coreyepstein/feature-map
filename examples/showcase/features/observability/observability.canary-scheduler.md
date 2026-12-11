---
id: observability.canary-scheduler
name: "Synthetic E2E Canary Scheduler"
area: observability
status: live
owner: priya
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "job"
  - kind: job
    name: "synthetic-canary-scheduler"
paths:
  - repo: meridian-workers
    prefix: "src/telemetry/canaries/"
checks:
  - name: "observability-canary-scheduler-canary"
    run: "in meridian-workers: cargo test --test observability_canary_scheduler_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T15:03:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98427673"
depends_on:
  - observability.metric-ingest
runs_on:
  - job-canary-runner
  - db-clickhouse-telemetry
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b8b26f"
---

# Synthetic E2E Canary Scheduler

Dispatches live real-path canaries every 15 minutes and records pass/fail evidence for every mapped feature.
