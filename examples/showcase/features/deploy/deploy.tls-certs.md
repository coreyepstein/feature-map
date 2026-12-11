---
id: deploy.tls-certs
name: "Automated ACME TLS Provisioning"
area: deploy
status: live
owner: elena
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "job"
  - kind: job
    name: "tls-cert-renewal"
paths:
  - repo: meridian-workers
    prefix: "src/deploy/tls/"
checks:
  - name: "deploy-tls-certs-canary"
    run: "in meridian-workers: cargo test --test deploy_tls_certs_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T07:19:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98423289"
depends_on: []
runs_on:
  - service-deploy-router
  - infra-edge-cdn
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b4d48f"
---

# Automated ACME TLS Provisioning

Mints and auto-renews wildcard and single-host TLS certificates via ACME HTTP-01 and DNS-01 challenges.
