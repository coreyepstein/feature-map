---
id: deploy.canary-split
name: "Weighted Canary Traffic Split"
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
    name: "PUT /v1/deploys/:id/traffic"
paths:
  - repo: meridian-api
    prefix: "src/deploy/canary/"
checks:
  - name: "deploy-canary-split-canary"
    run: "in meridian-api: cargo test --test deploy_canary_split_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T14:44:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98422604"
depends_on:
  - deploy.edge-publish
runs_on:
  - service-deploy-router
  - infra-edge-cdn
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b439e4"
---

# Weighted Canary Traffic Split

Shifts 5%, 25%, and 100% of production traffic progressively with automatic rollback on 5xx spikes.
