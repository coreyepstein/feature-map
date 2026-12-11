---
id: auth.org-rbac
name: "Organization RBAC Engine"
area: auth
status: live
owner: maya
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - "web"
  - kind: route
    name: "PUT /v1/orgs/:id/roles"
paths:
  - repo: meridian-api
    prefix: "src/auth/rbac/"
checks:
  - name: "auth-org-rbac-canary"
    run: "in meridian-api: cargo test --test auth_org_rbac_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T11:35:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98410685"
depends_on:
  - auth.session-verify
runs_on:
  - service-control-api
  - db-postgres-primary
verified_at: "2026-12-10"
verified_commit: "meridian-api@3a9b6ab"
---

# Organization RBAC Engine

Evaluates workspace, project, and environment role bindings stored in PostgreSQL with deterministic deny-overrides.
