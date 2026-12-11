---
id: auth.sso-saml
name: "Enterprise SAML 2.0 SSO"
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
    name: "POST /v1/auth/saml/acs"
paths:
  - repo: meridian-api
    prefix: "src/auth/saml/"
checks:
  - name: "auth-sso-saml-canary"
    run: "in meridian-api: cargo test --test auth_sso_saml_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T12:42:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98410822"
depends_on:
  - auth.org-rbac
runs_on:
  - service-control-api
  - db-postgres-primary
verified_at: "2026-12-10"
verified_commit: "meridian-api@3a9d59a"
---

# Enterprise SAML 2.0 SSO

Verifies signed SAML 2.0 assertions for Okta and Entra ID tenants and maps IdP groups to Meridian roles.
