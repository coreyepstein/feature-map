---
id: cli.billing-status
name: "CLI Usage & Spend Summary"
area: cli
status: live
owner: maya
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian billing status"
paths:
  - repo: meridian-cli
    prefix: "src/commands/billing_status.rs"
checks:
  - name: "cli-billing-status-canary"
    run: "in meridian-cli: cargo test --test cli_billing_status_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T13:25:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-cli/actions/runs/98425755"
depends_on:
  - billing.usage-ledger
  - billing.spend-caps
runs_on:
  - service-auth-gateway
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b7015d"
---

# CLI Usage & Spend Summary

Displays current-cycle metered usage, remaining allowance, and spend-cap headroom directly in the terminal.
