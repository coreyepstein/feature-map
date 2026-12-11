---
id: agents.model-fallback
name: "Multi-Provider Model Fallback"
area: agents
status: unverified
owner: tara
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
paths:
  - repo: meridian-workers
    prefix: "src/agents/routing/"
checks: none
depends_on:
  - agents.token-streaming
runs_on:
  - service-agent-runtime
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b1726b"
---

# Multi-Provider Model Fallback

Reroutes inference calls automatically to secondary model regions when primary providers return 429 or 5xx.

## Checks and tests

Checked `meridian-workers` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
