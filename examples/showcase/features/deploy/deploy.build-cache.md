---
id: deploy.build-cache
name: "Remote Turbo Build Cache"
area: deploy
status: live
owner: elena
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - kind: route
    name: "GET /v1/cache/artifacts/:hash"
paths:
  - repo: meridian-api
    prefix: "src/deploy/cache/"
checks:
  - name: "deploy-build-cache-canary"
    run: "in meridian-api: cargo test --test deploy_build_cache_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T16:58:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98422878"
depends_on:
  - deploy.artifact-registry
runs_on:
  - service-deploy-router
  - db-object-artifacts
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b477c2"
---

# Remote Turbo Build Cache

Shares deterministic Cargo and TypeScript build cache layers across CI runners and preview sandboxes.
