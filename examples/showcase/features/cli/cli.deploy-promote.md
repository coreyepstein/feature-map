---
id: cli.deploy-promote
name: "CLI Production Cutover"
area: cli
status: live
owner: elena
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian deploy promote"
paths:
  - repo: meridian-cli
    prefix: "src/commands/promote.rs"
checks:
  - name: "cli-deploy-promote-canary"
    run: "in meridian-cli: cargo test --test cli_deploy_promote_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T10:04:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-cli/actions/runs/98425344"
depends_on:
  - deploy.release-gates
runs_on:
  - service-deploy-router
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b6a490"
---

# CLI Production Cutover

Promotes a verified preview deployment to production after confirming all release gates are green.
