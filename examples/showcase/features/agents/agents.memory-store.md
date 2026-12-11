---
id: agents.memory-store
name: "Scoped Agent Memory Store"
area: agents
status: live
owner: tara
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
  - "sdk"
paths:
  - repo: meridian-workers
    prefix: "src/agents/memory/"
checks:
  - name: "agents-memory-store-canary"
    run: "in meridian-workers: cargo test --test agents_memory_store_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T16:46:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98417946"
depends_on:
  - sync.delta-stream
runs_on:
  - service-agent-runtime
  - db-object-artifacts
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b01e26"
---

# Scoped Agent Memory Store

Persists semantic and episodic run memories isolated per workspace and agent identity.
