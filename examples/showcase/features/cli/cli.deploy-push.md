---
id: cli.deploy-push
name: "CLI One-Command Deploy"
area: cli
status: live
owner: elena
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian deploy"
paths:
  - repo: meridian-cli
    prefix: "src/commands/deploy.rs"
checks:
  - name: "cli-deploy-push-canary"
    run: "in meridian-cli: cargo test --test cli_deploy_push_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T09:57:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-cli/actions/runs/98425207"
depends_on:
  - deploy.edge-publish
  - deploy.build-cache
runs_on:
  - service-deploy-router
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b685a1"
---

# CLI One-Command Deploy

Packs changed source files, streams remote build output, and returns the live preview or prod URL.
