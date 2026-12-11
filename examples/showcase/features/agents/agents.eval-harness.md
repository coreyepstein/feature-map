---
id: agents.eval-harness
name: "Golden-Set Agent Eval Suite"
area: agents
status: live
owner: priya
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "cli"
  - "api"
  - kind: route
    name: "POST /v1/agents/evals"
paths:
  - repo: meridian-workers
    prefix: "src/agents/evals/"
checks:
  - name: "agents-eval-harness-canary"
    run: "in meridian-workers: cargo test --test agents_eval_harness_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T10:28:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98418768"
depends_on:
  - agents.workflow-dag
runs_on:
  - service-agent-runtime
  - db-clickhouse-telemetry
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b0d7c0"
---

# Golden-Set Agent Eval Suite

Replays benchmark task fixtures against candidate prompt/model pairs and scores accuracy, latency, and cost.
