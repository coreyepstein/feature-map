---
id: deploy.env-secrets
name: "Encrypted Environment Config"
area: deploy
status: live
owner: devon
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
surfaces:
  - "web"
  - "api"
  - "cli"
  - kind: route
    name: "PUT /v1/projects/:id/env"
paths:
  - repo: meridian-api
    prefix: "src/deploy/env/"
checks:
  - name: "deploy-env-secrets-canary"
    run: "in meridian-api: cargo test --test deploy_env_secrets_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T08:26:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98423426"
depends_on:
  - auth.org-rbac
runs_on:
  - service-control-api
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b4f37e"
---

# Encrypted Environment Config

Encrypts per-environment runtime config values with KMS envelope keys and injects them at boot.
