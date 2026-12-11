---
id: cli.profile-switch
name: "Multi-Workspace Profile Switcher"
area: cli
status: unverified
owner: unknown
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian profile use"
paths:
  - repo: meridian-cli
    prefix: "src/commands/profile.rs"
checks: none
depends_on:
  - cli.login
runs_on: []
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b7baf7"
---

# Multi-Workspace Profile Switcher

Switches cleanly between personal, staging, and enterprise org credentials from a single config file.

## Checks and tests

Checked `meridian-cli` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
