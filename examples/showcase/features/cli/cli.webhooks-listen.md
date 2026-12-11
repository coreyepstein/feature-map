---
id: cli.webhooks-listen
name: "CLI Webhook Local Listener"
area: cli
status: unverified
owner: noah
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian webhooks listen"
paths:
  - repo: meridian-cli
    prefix: "src/commands/webhooks.rs"
checks:
  - name: "cli-webhooks-listen-canary"
    run: "in meridian-cli: cargo test --test cli_webhooks_listen_canary -- --ignored"
depends_on:
  - webhooks.local-tunnel
runs_on:
  - service-webhook-dispatcher
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b75e2a"
---

# CLI Webhook Local Listener

Opens an authenticated tunnel forwarding staging webhook events straight to a local dev server port.
