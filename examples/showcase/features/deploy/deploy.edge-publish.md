---
id: deploy.edge-publish
name: "Atomic Edge Deployment"
area: deploy
status: live
owner: elena
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
surfaces:
  - "api"
  - "cli"
  - kind: route
    name: "POST /v1/deploys"
paths:
  - repo: meridian-api
    prefix: "src/deploy/publish/"
checks:
  - name: "deploy-edge-publish-canary"
    run: "in meridian-api: cargo test --test deploy_edge_publish_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T11:23:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98422193"
depends_on:
  - deploy.artifact-registry
  - auth.session-verify
runs_on:
  - service-deploy-router
  - infra-edge-cdn
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b3dd17"
---

# Atomic Edge Deployment

Publishes immutable static and edge-worker bundles globally across 42 PoPs with zero-downtime pointer swaps.
