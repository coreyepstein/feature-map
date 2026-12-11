---
id: agents.prompt-registry
name: "Versioned Prompt Registry"
area: agents
status: live
owner: sam
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "POST /v1/agents/prompts"
paths:
  - repo: meridian-api
    prefix: "src/agents/prompts/"
checks:
  - name: "agents-prompt-registry-canary"
    run: "in meridian-api: cargo test --test agents_prompt_registry_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T06:00:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98418220"
depends_on:
  - auth.org-rbac
runs_on:
  - service-control-api
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b05c04"
---

# Versioned Prompt Registry

Manages immutable prompt templates with staged rollouts, diff previews, and instant version pinning.
