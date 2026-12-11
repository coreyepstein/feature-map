---
id: auth.audit-log
name: "Immutable Security Audit Log"
area: auth
status: live
owner: maya
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "GET /v1/orgs/:id/audit-events"
paths:
  - repo: meridian-api
    prefix: "src/auth/audit/"
checks:
  - name: "auth-audit-log-canary"
    run: "in meridian-api: cargo test --test auth_audit_log_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T15:03:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98411233"
depends_on:
  - auth.org-rbac
runs_on:
  - service-control-api
  - db-postgres-primary
verified_at: "2026-12-10"
verified_commit: "meridian-api@3aa3267"
---

# Immutable Security Audit Log

Records actor, IP, resource diff, and signature chain for every auth, billing, and deploy mutation.
