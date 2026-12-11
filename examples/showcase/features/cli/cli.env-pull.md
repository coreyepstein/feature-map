---
id: cli.env-pull
name: "Scoped Environment Pull"
area: cli
status: live
owner: devon
primary_repo: meridian-cli
repos:
  - meridian-cli
surfaces:
  - "cli"
  - kind: command
    name: "meridian env pull"
paths:
  - repo: meridian-cli
    prefix: "src/commands/env.rs"
checks:
  - name: "cli-env-pull-canary"
    run: "in meridian-cli: cargo test --test cli_env_pull_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T12:18:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-cli/actions/runs/98425618"
depends_on:
  - deploy.env-secrets
runs_on:
  - service-auth-gateway
verified_at: "2026-12-10"
verified_commit: "meridian-cli@3b6e26e"
---

# Scoped Environment Pull

Fetches development environment variables into an ephemeral local process without committing plaintext files.
