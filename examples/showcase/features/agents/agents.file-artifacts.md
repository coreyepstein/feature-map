---
id: agents.file-artifacts
name: "Agent Output Artifact Uploads"
area: agents
status: unverified
owner: unknown
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
paths:
  - repo: meridian-workers
    prefix: "src/agents/artifacts/"
checks: none
depends_on:
  - agents.sandbox-exec
runs_on:
  - service-agent-runtime
  - db-object-artifacts
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b1915a"
---

# Agent Output Artifact Uploads

Captures files generated inside agent microVMs and publishes time-limited download links.

## Checks and tests

Checked `meridian-workers` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
