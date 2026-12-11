---
id: observability.anomaly-detect
name: "Seasonal Traffic Anomaly Detector"
area: observability
status: unverified
owner: priya
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "job"
  - kind: job
    name: "anomaly-scan"
paths:
  - repo: meridian-workers
    prefix: "src/telemetry/anomaly/"
checks:
  - name: "observability-anomaly-detect-canary"
    run: "in meridian-workers: cargo test --test observability_anomaly_detect_canary -- --ignored"
depends_on:
  - observability.latency-histograms
runs_on:
  - job-canary-runner
  - db-clickhouse-telemetry
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b98af8"
---

# Seasonal Traffic Anomaly Detector

Flags sudden p99 latency regressions or silent drops in event ingestion against 14-day baselines.
