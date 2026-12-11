---
id: deploy.custom-domains
name: "Custom Domain Verification"
area: deploy
status: live
owner: elena
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "POST /v1/projects/:id/domains"
paths:
  - repo: meridian-api
    prefix: "src/deploy/domains/"
checks:
  - name: "deploy-custom-domains-canary"
    run: "in meridian-api: cargo test --test deploy_custom_domains_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T06:12:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98423152"
depends_on:
  - deploy.tls-certs
runs_on:
  - service-control-api
  - db-postgres-primary
  - infra-edge-cdn
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b4b5a0"
---

# Custom Domain Verification

Verifies CNAME/TXT DNS records and binds custom customer hostnames onto the edge router.
