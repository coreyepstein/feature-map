---
id: observability.blast-radius-api
name: "Infra Blast-Radius Reporter"
area: observability
status: unverified
owner: priya
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - kind: route
    name: "GET /v1/observability/impact/:resource"
paths:
  - repo: meridian-api
    prefix: "src/observability/blast_radius/"
checks:
  - name: "observability-blast-radius-api-canary"
    run: "in meridian-api: cargo test --test observability_blast_radius_api_canary -- --ignored"
depends_on:
  - observability.canary-scheduler
runs_on:
  - service-telemetry-ingest
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b9a9e7"
---

# Infra Blast-Radius Reporter

Computes which customer-facing features degrade when an upstream database, queue, or service fails.
