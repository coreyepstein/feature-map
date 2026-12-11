---
id: agents.subagent-handoff
name: "Subagent Delegation Protocol"
area: agents
status: unverified
owner: tara
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
  - "sdk"
paths:
  - repo: meridian-workers
    prefix: "src/agents/handoff/"
checks: none
depends_on:
  - agents.workflow-dag
runs_on:
  - service-agent-runtime
  - infra-queue-nats
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b0f6af"
---

# Subagent Delegation Protocol

Spawns bounded child worker contexts with scoped tool grants and structured completion messages.

## Checks and tests

Checked `meridian-workers` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
