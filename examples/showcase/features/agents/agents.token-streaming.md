---
id: agents.token-streaming
name: "SSE Token & Event Streaming"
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
  - kind: route
    name: "GET /v1/agents/runs/:id/stream"
paths:
  - repo: meridian-workers
    prefix: "src/agents/stream/"
  - repo: meridian-sdk
    prefix: "packages/ts/src/agents/stream.ts"
checks:
  - name: "agents-token-streaming-canary"
    run: "in meridian-workers: cargo test --test agents_token_streaming_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T15:39:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98417809"
depends_on:
  - agents.tool-router
runs_on:
  - service-agent-runtime
  - db-redis-sessions
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3afff37"
---

# SSE Token & Event Streaming

Streams incremental model tokens, tool progress states, and citations over resumable Server-Sent Events.
