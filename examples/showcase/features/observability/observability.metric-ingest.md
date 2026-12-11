---
id: observability.metric-ingest
name: "OTLP Span & Metric Ingestion"
area: observability
status: live
owner: priya
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
  - kind: route
    name: "POST /v1/otlp/traces"
paths:
  - repo: meridian-workers
    prefix: "src/telemetry/ingest/"
checks:
  - name: "observability-metric-ingest-canary"
    run: "in meridian-workers: cargo test --test observability_metric_ingest_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T11:35:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98427125"
depends_on: []
runs_on:
  - service-telemetry-ingest
  - db-clickhouse-telemetry
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b836b3"
---

# OTLP Span & Metric Ingestion

Ingests high-volume OTLP protobuf batches with adaptive tail sampling and sub-second ClickHouse writes.
