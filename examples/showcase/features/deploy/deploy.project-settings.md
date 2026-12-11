---
id: deploy.project-settings
name: "Project Build Configuration"
area: deploy
status: unverified
owner: sam
primary_repo: meridian-web
repos:
  - meridian-web
  - meridian-api
surfaces:
  - "web"
  - kind: screen
    name: "/projects/:id/settings"
paths:
  - repo: meridian-web
    prefix: "app/projects/settings/"
checks:
  - name: "deploy-project-settings-canary"
    run: "in meridian-web: pnpm test:e2e -- tests/e2e/deploy.project-settings.canary.spec.ts"
depends_on:
  - auth.org-rbac
runs_on:
  - service-control-api
  - app-meridian-console
verified_at: "2026-12-10"
verified_commit: "meridian-web@3b5315c"
---

# Project Build Configuration

Configures root directories, build commands, Node/Rust toolchains, and branch auto-deploy triggers.
