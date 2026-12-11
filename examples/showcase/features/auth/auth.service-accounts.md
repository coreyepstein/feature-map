---
id: auth.service-accounts
name: "Workload Service Accounts"
area: auth
status: unverified
owner: unknown
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - kind: route
    name: "POST /v1/service-accounts"
paths:
  - repo: meridian-api
    prefix: "src/auth/service_accounts/"
checks: none
depends_on:
  - auth.session-verify
runs_on:
  - service-auth-gateway
verified_at: "2026-12-10"
verified_commit: "meridian-api@3aaec01"
---

# Workload Service Accounts

Supports machine identities with OIDC federation for GitHub Actions and Kubernetes workloads.

## Checks and tests

Checked `meridian-api` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
