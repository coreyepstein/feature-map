---
id: cli.tui-monitor
name: "Interactive Terminal Fleet TUI"
area: cli
status: in-build
owner: sam
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian top"
paths:
  - repo: meridian-cli
    prefix: "src/tui/"
checks: none
depends_on:
  - observability.metric-ingest
runs_on:
  - service-telemetry-ingest
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b7f8d5"
---

# Interactive Terminal Fleet TUI

Renders a live keyboard-driven terminal dashboard of active deploys, agent sandboxes, and canary health.
