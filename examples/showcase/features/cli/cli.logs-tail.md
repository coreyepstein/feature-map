---
id: cli.logs-tail
name: "Live Structured Log Tail"
area: cli
status: live
owner: priya
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian logs --follow"
paths:
  - repo: meridian-cli
    prefix: "src/commands/logs.rs"
checks:
  - name: "cli-logs-tail-canary"
    run: "in meridian-cli: cargo test --test cli_logs_tail_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T11:11:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-cli/actions/runs/98425481"
depends_on:
  - observability.log-search
runs_on:
  - service-telemetry-ingest
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b6c37f"
---

# Live Structured Log Tail

Streams filtered production request, worker, and agent logs in real time with JSON or compact formatting.
