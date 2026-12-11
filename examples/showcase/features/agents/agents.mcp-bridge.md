---
id: agents.mcp-bridge
name: "MCP Server Tool Bridge"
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
    prefix: "src/agents/mcp/"
checks:
  - name: "agents-mcp-bridge-canary"
    run: "in meridian-workers: cargo test --test agents_mcp_bridge_canary -- --ignored"
depends_on:
  - agents.tool-router
runs_on:
  - service-agent-runtime
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b1537c"
---

# MCP Server Tool Bridge

Connects external Model Context Protocol servers with per-workspace credential injection and schema caching.
