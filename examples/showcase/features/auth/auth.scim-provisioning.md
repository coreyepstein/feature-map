---
id: auth.scim-provisioning
name: "SCIM Directory Sync"
area: auth
status: live
owner: devon
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - kind: route
    name: "POST /scim/v2/Users"
paths:
  - repo: meridian-api
    prefix: "src/auth/scim/"
checks:
  - name: "auth-scim-provisioning-canary"
    run: "in meridian-api: cargo test --test auth_scim_provisioning_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T13:49:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98410959"
depends_on:
  - auth.org-rbac
runs_on:
  - service-control-api
verified_at: "2026-12-10"
verified_commit: "meridian-api@3a9f489"
---

# SCIM Directory Sync

Automates member provisioning, group membership updates, and immediate offboarding from enterprise directories.
