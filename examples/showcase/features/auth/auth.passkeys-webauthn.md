---
id: auth.passkeys-webauthn
name: "Passkey & WebAuthn Sign-In"
area: auth
status: live
owner: devon
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "POST /v1/auth/passkeys/verify"
paths:
  - repo: meridian-api
    prefix: "src/auth/webauthn/"
  - repo: meridian-web
    prefix: "app/login/passkey/"
checks:
  - name: "auth-passkeys-webauthn-canary"
    run: "in meridian-api: cargo test --test auth_passkeys_webauthn_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T09:21:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98410411"
depends_on:
  - auth.session-verify
runs_on:
  - service-auth-gateway
  - db-redis-sessions
verified_at: "2026-12-10"
verified_commit: "meridian-api@3a978cd"
---

# Passkey & WebAuthn Sign-In

Supports FIDO2 hardware keys and platform passkeys with per-challenge Redis nonces.
