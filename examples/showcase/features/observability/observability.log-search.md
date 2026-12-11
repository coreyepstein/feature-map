---
id: observability.log-search
name: "Full-Text Structured Log Search"
area: observability
status: live
owner: priya
primary_repo: meridian-workers
repos:
  - meridian-workers
  - meridian-web
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "POST /v1/telemetry/logs/query"
paths:
  - repo: meridian-workers
    prefix: "src/telemetry/logs/"
checks:
  - name: "observability-log-search-canary"
    run: "in meridian-workers: cargo test --test observability_log_search_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T12:42:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98427262"
depends_on:
  - observability.metric-ingest
runs_on:
  - service-telemetry-ingest
  - db-clickhouse-telemetry
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b855a2"
---

# Full-Text Structured Log Search

Queries indexed JSON logs across deploys and services using fast inverted bloom-filter indices.
