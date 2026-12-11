---
id: agents.budget-guardrails
name: "Token & Cost Guardrails"
area: agents
status: live
owner: tara
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - "web"
  - kind: route
    name: "PUT /v1/agents/budgets"
paths:
  - repo: meridian-api
    prefix: "src/agents/guardrails/"
checks:
  - name: "agents-budget-guardrails-canary"
    run: "in meridian-api: cargo test --test agents_budget_guardrails_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T07:07:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98418357"
depends_on:
  - billing.spend-caps
runs_on:
  - service-control-api
verified_at: "2026-12-10"
verified_commit: "meridian-api@3b07af3"
---

# Token & Cost Guardrails

Enforces per-run step ceilings, model allowlists, and workspace token caps before dispatching turns.
