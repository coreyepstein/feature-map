---
id: cli.doctor
name: "CLI Diagnostics & Doctor"
area: cli
status: unverified
owner: sam
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian doctor"
paths:
  - repo: meridian-cli
    prefix: "src/commands/doctor.rs"
checks:
  - name: "cli-doctor-canary"
    run: "in meridian-cli: cargo test --test cli_doctor_canary -- --ignored"
depends_on:
  - cli.whoami
runs_on: []
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b77d19"
---

# CLI Diagnostics & Doctor

Verifies CLI version, TLS roots, keychain access, WebSocket reachability, and local config syntax.
