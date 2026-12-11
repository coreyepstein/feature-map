---
id: auth.session-inspector
name: "Active Session Manager UI"
area: auth
status: unverified
owner: sam
primary_repo: meridian-web
repos:
  - meridian-web
surfaces:
  - "web"
  - kind: screen
    name: "/settings/sessions"
paths:
  - repo: meridian-web
    prefix: "app/settings/sessions/"
checks: none
depends_on:
  - auth.token-revocation
runs_on:
  - app-meridian-console
verified_at: "2026-12-10"
verified_commit: "meridian-web@3ab0af0"
---

# Active Session Manager UI

Lists active browser and CLI sessions with geolocation metadata and one-click remote sign-out.

## Checks and tests

Checked `meridian-web` end-to-end suites and workflows; only unit tests exist so far. Real-service canary pending.
