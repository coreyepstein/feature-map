---
id: cli.completions
name: "Shell Autocompletions"
area: cli
status: unverified
owner: sam
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian completions zsh"
paths:
  - repo: meridian-cli
    prefix: "src/commands/completions.rs"
checks: none
depends_on: []
runs_on: []
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b79c08"
---

# Shell Autocompletions

Generates zsh, bash, and fish tab-completion scripts including dynamic project and environment flags.

## Checks and tests

Checked `meridian-cli` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
