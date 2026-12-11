---
id: agents.sandbox-exec
name: "MicroVM Sandbox Execution"
area: agents
status: live
owner: tara
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
  - kind: route
    name: "POST /v1/agents/exec"
paths:
  - repo: meridian-workers
    prefix: "src/agents/sandbox/"
checks:
  - name: "agents-sandbox-exec-canary"
    run: "in meridian-workers: cargo test --test agents_sandbox_exec_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T12:18:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98417398"
depends_on:
  - auth.session-verify
runs_on:
  - service-agent-runtime
  - infra-sandbox-pool
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3afa26a"
---

# MicroVM Sandbox Execution

Boots an isolated Firecracker microVM in under 300ms with strict egress policy and ephemeral workspace mount.
