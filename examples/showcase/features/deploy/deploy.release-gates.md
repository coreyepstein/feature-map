---
id: deploy.release-gates
name: "Pre-Promotion Health Gates"
area: deploy
status: live
owner: elena
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - kind: route
    name: "POST /v1/deploys/:id/promote"
paths:
  - repo: meridian-api
    prefix: "src/deploy/gates/"
checks:
  - name: "deploy-release-gates-canary"
    run: "in meridian-api: cargo test --test deploy_release_gates_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T09:33:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98423563"
depends_on:
  - deploy.release-ledger
runs_on:
  - service-control-api
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b5126d"
---

# Pre-Promotion Health Gates

Blocks production cutovers unless required E2E smoke checks and approval rules pass on the target SHA.
