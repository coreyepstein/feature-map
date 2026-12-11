---
id: deploy.blue-green-db
name: "Blue-Green Migration Previews"
area: deploy
status: in-build
owner: elena
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - "cli"
paths:
  - repo: meridian-api
    prefix: "src/deploy/blue_green/"
checks: none
depends_on:
  - deploy.preview-envs
runs_on:
  - service-deploy-router
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b5cc07"
---

# Blue-Green Migration Previews

Clones lightweight schema snapshots alongside PR previews to validate forward-compatible migrations.
