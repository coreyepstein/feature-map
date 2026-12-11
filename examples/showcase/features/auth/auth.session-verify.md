---
id: auth.session-verify
name: "Edge Session Verification"
area: auth
status: live
owner: devon
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-sdk
surfaces:
  - "api"
  - kind: route
    name: "POST /v1/auth/verify"
paths:
  - repo: meridian-api
    prefix: "src/auth/session/verify.rs"
checks:
  - name: "auth-session-verify-canary"
    run: "in meridian-api: cargo test --test auth_session_verify_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T06:00:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98410000"
depends_on:
  - auth.token-revocation
runs_on:
  - service-auth-gateway
  - db-redis-sessions
verified_at: "2026-12-10"
verified_commit: "meridian-api@3a91c00"
---

# Edge Session Verification

Validates short-lived session JWTs and revocation epochs at the edge in under 3ms using Redis read-through caching.
