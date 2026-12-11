---
id: auth.step-up-approval
name: "Step-Up Biometric Re-Auth"
area: auth
status: in-build
owner: devon
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "web"
  - "api"
paths:
  - repo: meridian-api
    prefix: "src/auth/step_up/"
checks: none
depends_on:
  - auth.passkeys-webauthn
runs_on:
  - service-auth-gateway
verified_at: "2026-12-10"
verified_commit: "meridian-api@3ab29df"
---

# Step-Up Biometric Re-Auth

Requires fresh WebAuthn verification before destructive org deletion or key export operations.
