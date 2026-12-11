---
id: webhooks.schema-catalog
name: "Interactive Event Schema Catalog"
area: webhooks
status: unverified
owner: unknown
primary_repo: meridian-web
repos:
  - meridian-web
surfaces:
  - "web"
  - kind: screen
    name: "/webhooks/schemas"
paths:
  - repo: meridian-web
    prefix: "app/webhooks/catalog/"
checks: none
depends_on: []
runs_on:
  - app-meridian-console
verified_at: "2026-12-10"
verified_commit: "meridian-web@3b3804a"
---

# Interactive Event Schema Catalog

Publishes interactive JSON Schema docs and sample payloads for every Meridian domain event.

## Checks and tests

Checked `meridian-web` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
