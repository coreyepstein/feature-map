---
id: auth.api-key-issuance
name: "Scoped API Key Issuance"
area: auth
status: live
owner: maya
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
surfaces:
  - "api"
  - "web"
  - kind: route
    name: "POST /v1/api-keys"
paths:
  - repo: meridian-api
    prefix: "src/auth/keys/"
checks:
  - name: "auth-api-key-issuance-canary"
    run: "in meridian-api: cargo test --test auth_api_key_issuance_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T14:56:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98411096"
depends_on:
  - auth.org-rbac
runs_on:
  - service-control-api
verified_at: "2026-12-10"
verified_commit: "meridian-api@3aa1378"
---

# Scoped API Key Issuance

Mints prefix-scoped bearer tokens with fine-grained permissions, expiry windows, and SHA-256 hash storage.
