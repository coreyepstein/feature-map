---
id: auth.org-invitations
name: "Workspace Member Invites"
area: auth
status: live
owner: sam
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "POST /v1/orgs/:id/invites"
paths:
  - repo: meridian-api
    prefix: "src/auth/invites/"
checks:
  - name: "auth-org-invitations-canary"
    run: "in meridian-api: cargo test --test auth_org_invitations_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T16:10:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98411370"
depends_on:
  - auth.org-rbac
runs_on:
  - service-control-api
verified_at: "2026-12-10"
verified_commit: "meridian-api@3aa5156"
---

# Workspace Member Invites

Dispatches expiring single-use workspace invite links and enforces domain-verified auto-join rules.
