---
id: deploy.artifact-registry
name: "Immutable Build Artifact Registry"
area: deploy
status: live
owner: elena
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - kind: route
    name: "PUT /v1/artifacts/:digest"
paths:
  - repo: meridian-api
    prefix: "src/deploy/artifacts/"
checks:
  - name: "deploy-artifact-registry-canary"
    run: "in meridian-api: cargo test --test deploy_artifact_registry_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T15:51:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98422741"
depends_on: []
runs_on:
  - service-deploy-router
  - db-object-artifacts
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b458d3"
---

# Immutable Build Artifact Registry

Stores content-addressed deploy tarballs, sourcemaps, and provenance attestations in object storage.
