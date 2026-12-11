---
id: observability.slo-config
name: "SLO Objective Definitions"
area: observability
status: live
owner: priya
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "POST /v1/observability/slos"
paths:
  - repo: meridian-api
    prefix: "src/observability/slos/"
checks:
  - name: "observability-slo-config-canary"
    run: "in meridian-api: cargo test --test observability_slo_config_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T16:10:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98427810"
depends_on:
  - auth.org-rbac
runs_on:
  - service-control-api
  - db-postgres-primary
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b8d15e"
---

# SLO Objective Definitions

Stores availability and latency error-budget targets per service and customer-facing feature.
