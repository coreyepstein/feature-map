---
id: webhooks.circuit-breaker
name: "Per-Endpoint Circuit Breaker"
area: webhooks
status: live
owner: noah
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
paths:
  - repo: meridian-workers
    prefix: "src/webhooks/circuit/"
checks:
  - name: "webhooks-circuit-breaker-canary"
    run: "in meridian-workers: cargo test --test webhooks_circuit_breaker_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T14:20:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-workers/actions/runs/98420960"
depends_on: []
runs_on:
  - service-webhook-dispatcher
  - db-redis-sessions
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b2c6b0"
---

# Per-Endpoint Circuit Breaker

Trips endpoints that fail 50 consecutive deliveries into half-open probe mode to protect shared worker pools.
