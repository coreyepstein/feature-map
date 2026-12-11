---
id: agents.workflow-dag
name: "Parallel Workflow DAG Engine"
area: agents
status: live
owner: tara
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
  - "sdk"
  - kind: route
    name: "POST /v1/agents/workflows"
paths:
  - repo: meridian-workers
    prefix: "src/agents/dag/"
checks:
  - name: "agents-workflow-dag-canary"
    run: "in meridian-workers: cargo test --test agents_workflow_dag_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T14:32:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98417672"
depends_on:
  - agents.tool-router
runs_on:
  - service-agent-runtime
  - infra-queue-nats
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3afe048"
---

# Parallel Workflow DAG Engine

Orchestrates fan-out/fan-in multi-agent graphs with checkpointed retries and deterministic step outputs.
