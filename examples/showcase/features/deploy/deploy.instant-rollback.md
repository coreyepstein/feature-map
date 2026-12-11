---
id: deploy.instant-rollback
name: "One-Click Instant Rollback"
area: deploy
status: live
owner: elena
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - "web"
  - "cli"
  - kind: route
    name: "POST /v1/deploys/:id/rollback"
paths:
  - repo: meridian-api
    prefix: "src/deploy/rollback/"
checks:
  - name: "deploy-instant-rollback-canary"
    run: "in meridian-api: cargo test --test deploy_instant_rollback_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T13:37:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98422467"
depends_on:
  - deploy.edge-publish
runs_on:
  - service-deploy-router
  - infra-edge-cdn
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b41af5"
---

# One-Click Instant Rollback

Re-points edge routing tables back to any previous immutable artifact digest in under 400ms.
