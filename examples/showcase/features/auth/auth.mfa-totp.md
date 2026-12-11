---
id: auth.mfa-totp
name: "Multi-Factor TOTP Enrollment"
area: auth
status: unverified
owner: devon
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "POST /v1/auth/mfa/verify"
paths:
  - repo: meridian-api
    prefix: "src/auth/mfa/"
checks: none
depends_on:
  - auth.session-verify
runs_on:
  - service-auth-gateway
  - db-redis-sessions
verified_at: "2026-12-10"
verified_commit: "meridian-api@3a997bc"
---

# Multi-Factor TOTP Enrollment

Enrolls authenticator-app TOTP factors and single-use recovery codes for elevated account actions.

## Checks and tests

Checked `meridian-api` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
