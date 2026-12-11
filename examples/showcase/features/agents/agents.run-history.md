---
id: agents.run-history
name: "Agent Run Ledger & Transcripts"
area: agents
status: live
owner: tara
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "GET /v1/agents/runs"
paths:
  - repo: meridian-api
    prefix: "src/agents/runs/"
checks:
  - name: "agents-run-history-canary"
    run: "in meridian-api: cargo test --test agents_run_history_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T17:53:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98418083"
depends_on:
  - agents.workflow-dag
runs_on:
  - service-control-api
  - db-postgres-primary
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b03d15"
---

# Agent Run Ledger & Transcripts

Indexes completed and in-flight agent runs, token counts, and artifact links for audit and replay.
