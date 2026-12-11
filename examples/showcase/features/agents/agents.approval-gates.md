---
id: agents.approval-gates
name: "Human-in-the-Loop Approvals"
area: agents
status: live
owner: tara
primary_repo: meridian-workers
repos:
  - meridian-workers
  - meridian-web
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "POST /v1/agents/approvals/:id"
paths:
  - repo: meridian-workers
    prefix: "src/agents/approvals/"
checks:
  - name: "agents-approval-gates-canary"
    run: "in meridian-workers: cargo test --test agents_approval_gates_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T08:14:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98418494"
depends_on:
  - agents.run-history
  - webhooks.emit-event
runs_on:
  - service-agent-runtime
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b099e2"
---

# Human-in-the-Loop Approvals

Suspends high-impact agent tool calls cleanly until an authorized human approves or rejects in the console.
