---
id: deploy.git-hooks
name: "GitHub App Push Integration"
area: deploy
status: unverified
owner: elena
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
paths:
  - repo: meridian-workers
    prefix: "src/deploy/github_app/"
checks: none
depends_on:
  - deploy.preview-envs
runs_on:
  - service-deploy-router
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b58e29"
---

# GitHub App Push Integration

Receives GitHub installation push and PR events to trigger automated preview and production builds.

## Checks and tests

Checked `meridian-workers` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
