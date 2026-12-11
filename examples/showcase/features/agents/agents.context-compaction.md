---
id: agents.context-compaction
name: "Sliding Context Compaction"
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
    prefix: "src/agents/compaction/"
checks:
  - name: "agents-context-compaction-canary"
    run: "in meridian-workers: cargo test --test agents_context_compaction_canary -- --ignored"
depends_on:
  - agents.memory-store
runs_on:
  - service-agent-runtime
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b1159e"
---

# Sliding Context Compaction

Summarizes older tool traces automatically before hitting model context ceilings while preserving exact file citations.
