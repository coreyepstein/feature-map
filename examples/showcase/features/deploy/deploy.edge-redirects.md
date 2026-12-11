---
id: deploy.edge-redirects
name: "Declarative Edge Redirect Rules"
area: deploy
status: unverified
owner: elena
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
paths:
  - repo: meridian-api
    prefix: "src/deploy/redirects/"
checks:
  - name: "deploy-edge-redirects-canary"
    run: "in meridian-api: cargo test --test deploy_edge_redirects_canary -- --ignored"
depends_on:
  - deploy.edge-publish
runs_on:
  - service-deploy-router
  - infra-edge-cdn
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b56f3a"
---

# Declarative Edge Redirect Rules

Compiles `meridian.json` rewrite, header, and 301/308 redirect tables straight into edge routing memory.
