---
id: webhooks.subscription-filters
name: "Event Topic & JSONPath Filters"
area: webhooks
status: live
owner: noah
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - "web"
  - kind: route
    name: "PUT /v1/webhooks/endpoints/:id/filters"
paths:
  - repo: meridian-api
    prefix: "src/webhooks/filters/"
checks:
  - name: "webhooks-subscription-filters-canary"
    run: "in meridian-api: cargo test --test webhooks_subscription_filters_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T11:59:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98420549"
depends_on:
  - webhooks.endpoint-crud
runs_on:
  - service-control-api
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b269e3"
---

# Event Topic & JSONPath Filters

Compiles glob event masks and payload predicates so endpoints receive only matching workspace events.
