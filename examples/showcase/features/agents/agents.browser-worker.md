---
id: agents.browser-worker
name: "Headless Browser Tool Worker"
area: agents
status: in-build
owner: tara
primary_repo: meridian-workers
repos:
  - meridian-workers
surfaces:
  - "api"
paths:
  - repo: meridian-workers
    prefix: "src/agents/browser/"
checks: none
depends_on:
  - agents.sandbox-exec
runs_on:
  - infra-sandbox-pool
verified_at: "2026-12-10"
verified_commit: "meridian-workers@3b1b049"
---

# Headless Browser Tool Worker

Gives agents a sandboxed Chromium tab for visual QA screenshots and DOM verification.
