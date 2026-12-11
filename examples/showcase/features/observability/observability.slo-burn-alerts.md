---
id: observability.slo-burn-alerts
name: "Multi-Window SLO Burn Alerts"
area: observability
status: live
owner: priya
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "job"
  - kind: job
    name: "slo-burn-evaluator"
paths:
  - repo: meridian-workers
    prefix: "src/telemetry/slo_burn/"
checks:
  - name: "observability-slo-burn-alerts-canary"
    run: "in meridian-workers: cargo test --test observability_slo_burn_alerts_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T17:17:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98427947"
depends_on:
  - observability.slo-config
  - observability.latency-histograms
runs_on:
  - job-canary-runner
  - db-clickhouse-telemetry
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b8f04d"
---

# Multi-Window SLO Burn Alerts

Pages on-call channels when fast (1h) and slow (6h) error-budget burn rates cross alert thresholds.
