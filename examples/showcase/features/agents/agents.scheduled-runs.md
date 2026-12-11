---
id: agents.scheduled-runs
name: "Cron Scheduled Agent Jobs"
area: agents
status: live
owner: tara
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
  - "job"
  - kind: route
    name: "POST /v1/agents/schedules"
paths:
  - repo: meridian-workers
    prefix: "src/agents/schedules/"
checks:
  - name: "agents-scheduled-runs-canary"
    run: "in meridian-workers: cargo test --test agents_scheduled_runs_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T09:21:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98418631"
depends_on:
  - agents.budget-guardrails
runs_on:
  - service-agent-runtime
  - infra-queue-nats
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b0b8d1"
---

# Cron Scheduled Agent Jobs

Triggers recurring autonomous agent runs with jittered cron windows and overlap lock protection.
