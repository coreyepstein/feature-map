---
id: deploy.preview-envs
name: "Pull-Request Preview Environments"
area: deploy
status: live
owner: elena
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - "web"
  - kind: route
    name: "POST /v1/deploys/previews"
paths:
  - repo: meridian-api
    prefix: "src/deploy/previews/"
checks:
  - name: "deploy-preview-envs-canary"
    run: "in meridian-api: cargo test --test deploy_preview_envs_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T12:30:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98422330"
depends_on:
  - deploy.edge-publish
  - deploy.build-cache
runs_on:
  - service-deploy-router
  - infra-sandbox-pool
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b3fc06"
---

# Pull-Request Preview Environments

Spins up isolated branch preview URLs on every pull request and posts live status comments to GitHub.
