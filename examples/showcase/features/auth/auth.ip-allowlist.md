---
id: auth.ip-allowlist
name: "CIDR IP Allowlist Enforcement"
area: auth
status: unverified
owner: devon
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - "web"
  - kind: route
    name: "PUT /v1/orgs/:id/ip-allowlist"
paths:
  - repo: meridian-api
    prefix: "src/auth/ip_policy/"
checks:
  - name: "auth-ip-allowlist-canary"
    run: "in meridian-api: cargo test --test auth_ip_allowlist_canary -- --ignored"
depends_on:
  - auth.org-rbac
runs_on:
  - service-control-api
verified_at: "2026-12-10"
verified_commit: "meridian-api@3aa7045"
---

# CIDR IP Allowlist Enforcement

Restricts API and console traffic for enterprise workspaces to approved corporate CIDR blocks.
