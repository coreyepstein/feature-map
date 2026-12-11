---
id: agents.trace-replay
name: "Deterministic Trace Replay"
area: agents
status: unverified
owner: priya
primary_repo: meridian-web
repos:
  - meridian-web
surfaces:
  - "web"
  - kind: screen
    name: "/agents/runs/:id/replay"
paths:
  - repo: meridian-web
    prefix: "app/agents/replay/"
checks:
  - name: "agents-trace-replay-canary"
    run: "in meridian-web: pnpm test:e2e -- tests/e2e/agents.trace-replay.canary.spec.ts"
depends_on:
  - observability.trace-explorer
runs_on:
  - app-meridian-console
  - db-clickhouse-telemetry
verified_at: "2026-12-10"
verified_commit: "meridian-web@3b1348d"
---

# Deterministic Trace Replay

Steps through every prompt, tool call, and sandbox stdout frame of a past agent run in the browser.
