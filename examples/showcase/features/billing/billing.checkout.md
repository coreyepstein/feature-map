---
id: billing.checkout
name: "Hosted Checkout"
area: billing
status: live
owner: maya
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
  - meridian-cli
surfaces:
  - "web"
  - "api"
  - "cli"
  - kind: route
    name: "POST /v1/checkout"
  - kind: command
    name: "meridian billing checkout"
  - kind: screen
    name: "/billing/checkout"
paths:
  - repo: meridian-api
    prefix: "src/billing/checkout/"
  - repo: meridian-web
    prefix: "app/checkout/"
  - repo: meridian-cli
    prefix: "src/commands/billing_checkout.rs"
checks:
  - name: "checkout-live-canary"
    run: "in meridian-api: cargo test --test checkout_live_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T16:40:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98415210"
depends_on:
  - auth.session-verify
  - billing.tax-calc
  - webhooks.emit-event
runs_on:
  - service-billing-engine
  - db-postgres-primary
verified_at: "2026-12-10"
verified_commit: "meridian-api@3ab48ce"
---

# Hosted Checkout

Creates idempotent hosted checkout sessions with real-time tax computation, instant seat activation, and signed billing webhooks.
