---
id: auth.oauth-oidc
name: "OAuth 2.1 & OIDC Login"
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
    name: "GET /v1/auth/oauth/callback"
  - kind: screen
    name: "/login"
paths:
  - repo: meridian-api
    prefix: "src/auth/oauth/"
  - repo: meridian-web
    prefix: "app/login/oauth/"
checks:
  - name: "auth-oauth-oidc-canary"
    run: "in meridian-api: cargo test --test auth_oauth_oidc_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T08:14:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98410274"
depends_on:
  - auth.session-verify
runs_on:
  - service-auth-gateway
  - app-meridian-console
verified_at: "2026-12-10"
verified_commit: "meridian-api@3a959de"
---

# OAuth 2.1 & OIDC Login

Handles PKCE OAuth 2.1 login flows for GitHub, Google, and GitLab identity providers with strict state validation.
