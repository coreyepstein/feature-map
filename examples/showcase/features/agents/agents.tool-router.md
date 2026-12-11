---
id: agents.tool-router
name: "Structured Tool Call Router"
area: agents
status: live
owner: tara
primary_repo: meridian-workers
repos:
  - meridian-workers
  - meridian-sdk
surfaces:
  - "api"
  - "sdk"
paths:
  - repo: meridian-workers
    prefix: "src/agents/tools/"
checks:
  - name: "agents-tool-router-canary"
    run: "in meridian-workers: cargo test --test agents_tool_router_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T13:25:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98417535"
depends_on:
  - agents.sandbox-exec
runs_on:
  - service-agent-runtime
  - pkg-sdk-ts
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3afc159"
---

# Structured Tool Call Router

Validates JSON-schema tool arguments, enforces per-tool timeouts, and captures structured tool outputs.
