---
id: auth.rate-limiter
name: "Adaptive Auth Rate Limiter"
area: auth
status: live
owner: devon
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
paths:
  - repo: meridian-api
    prefix: "src/auth/rate_limit/"
checks:
  - name: "auth-rate-limiter-canary"
    run: "in meridian-api: cargo test --test auth_rate_limiter_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T07:31:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98411781"
depends_on: []
runs_on:
  - service-auth-gateway
  - db-redis-sessions
verified_at: "2026-12-10"
verified_commit: "meridian-api@3aaae23"
---

# Adaptive Auth Rate Limiter

Protects login, token exchange, and passwordless routes with sliding-window Redis token buckets.
