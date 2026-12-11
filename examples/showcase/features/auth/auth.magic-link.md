---
id: auth.magic-link
name: "Passwordless Magic Link"
area: auth
status: unverified
owner: sam
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "POST /v1/auth/magic-link"
paths:
  - repo: meridian-api
    prefix: "src/auth/magic_link/"
checks:
  - name: "auth-magic-link-canary"
    run: "in meridian-api: cargo test --test auth_magic_link_canary -- --ignored"
depends_on:
  - auth.rate-limiter
runs_on:
  - service-auth-gateway
  - db-redis-sessions
verified_at: "2026-12-10"
verified_commit: "meridian-api@3aacd12"
---

# Passwordless Magic Link

Sends single-use email sign-in tokens bound to the requesting browser fingerprint.
