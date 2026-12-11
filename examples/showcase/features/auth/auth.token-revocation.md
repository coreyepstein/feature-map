---
id: auth.token-revocation
name: "Instant Token Revocation"
area: auth
status: live
owner: devon
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - kind: route
    name: "POST /v1/auth/revoke"
paths:
  - repo: meridian-api
    prefix: "src/auth/revocation/"
checks:
  - name: "auth-token-revocation-canary"
    run: "in meridian-api: cargo test --test auth_token_revocation_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T07:07:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98410137"
depends_on: []
runs_on:
  - service-auth-gateway
  - db-redis-sessions
verified_at: "2026-12-10"
verified_commit: "meridian-api@3a93aef"
---

# Instant Token Revocation

Publishes session and key revocation markers across Redis shards so compromised credentials fail immediately.
