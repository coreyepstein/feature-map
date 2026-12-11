---
id: deploy.release-ledger
name: "Deployment Release Ledger"
area: deploy
status: live
owner: elena
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "GET /v1/projects/:id/releases"
paths:
  - repo: meridian-api
    prefix: "src/deploy/ledger/"
checks:
  - name: "deploy-release-ledger-canary"
    run: "in meridian-api: cargo test --test deploy_release_ledger_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T17:05:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98423015"
depends_on:
  - deploy.edge-publish
  - auth.org-rbac
runs_on:
  - service-control-api
  - db-postgres-primary
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b496b1"
---

# Deployment Release Ledger

Persists commit SHAs, deployer identity, release notes, and active environment pointers in PostgreSQL.
