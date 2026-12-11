---
id: cli.agent-run
name: "CLI Agent Task Runner"
area: cli
status: live
owner: tara
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian agent run"
paths:
  - repo: meridian-cli
    prefix: "src/commands/agent.rs"
checks:
  - name: "cli-agent-run-canary"
    run: "in meridian-cli: cargo test --test cli_agent_run_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T15:39:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-cli/actions/runs/98426029"
depends_on:
  - agents.token-streaming
runs_on:
  - service-agent-runtime
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b73f3b"
---

# CLI Agent Task Runner

Dispatches an agent workflow from the CLI and streams formatted tool calls and diffs back to stdout.
