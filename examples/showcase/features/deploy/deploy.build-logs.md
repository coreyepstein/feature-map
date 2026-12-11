---
id: deploy.build-logs
name: "Live Streaming Build Logs"
area: deploy
status: unverified
owner: sam
primary_repo: meridian-web
repos:
  - meridian-web
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "GET /v1/deploys/:id/logs"
paths:
  - repo: meridian-web
    prefix: "app/deploys/logs/"
checks: none
depends_on:
  - deploy.preview-envs
runs_on:
  - app-meridian-console
  - service-telemetry-ingest
verified_at: "2026-12-10"
verified_commit: "meridian-web@3b5504b"
---

# Live Streaming Build Logs

Streams ANSI-colored build step stdout/stderr live to both the web console and `meridian logs`.

## Checks and tests

Checked `meridian-web` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
