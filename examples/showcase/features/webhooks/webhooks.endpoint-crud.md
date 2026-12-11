---
id: webhooks.endpoint-crud
name: "Webhook Endpoint Management"
area: webhooks
status: live
owner: noah
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "POST /v1/webhooks/endpoints"
paths:
  - repo: meridian-api
    prefix: "src/webhooks/endpoints/"
checks:
  - name: "webhooks-endpoint-crud-canary"
    run: "in meridian-api: cargo test --test webhooks_endpoint_crud_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T10:52:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98420412"
depends_on:
  - auth.org-rbac
runs_on:
  - service-control-api
  - db-postgres-primary
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b24af4"
---

# Webhook Endpoint Management

Registers, updates, pauses, and deletes HTTPS webhook destinations with SSRF destination validation.
