---
id: observability.alert-routing
name: "On-Call Alert Routing Policies"
area: observability
status: live
owner: priya
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "PUT /v1/observability/routes"
paths:
  - repo: meridian-api
    prefix: "src/observability/alerts/"
checks:
  - name: "observability-alert-routing-canary"
    run: "in meridian-api: cargo test --test observability_alert_routing_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T06:24:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98428084"
depends_on:
  - observability.slo-config
runs_on:
  - service-control-api
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b90f3c"
---

# On-Call Alert Routing Policies

Maps severity rules and feature areas to Slack channels, PagerDuty schedules, and webhook endpoints.
