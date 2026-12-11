---
id: auth.device-flow
name: "CLI OAuth Device Flow"
area: auth
status: live
owner: devon
primary_repo: meridian-api
repos:
  - meridian-api
  - meridian-web
surfaces:
  - "api"
  - "web"
  - kind: route
    name: "POST /v1/auth/device/code"
paths:
  - repo: meridian-api
    prefix: "src/auth/device_flow/"
checks:
  - name: "auth-device-flow-canary"
    run: "in meridian-api: cargo test --test auth_device_flow_canary -- --ignored"
last_check:
  result: pass
  at: "2026-12-10T06:24:00Z"
  by: "github-actions"
  evidence: "https://github.com/meridian-cloud/meridian-api/actions/runs/98411644"
depends_on:
  - auth.session-verify
runs_on:
  - service-auth-gateway
  - db-redis-sessions
verified_at: "2026-12-10"
verified_commit: "meridian-api@3aa8f34"
---

# CLI OAuth Device Flow

Issues short-lived user verification codes so headless terminals can authenticate safely through the browser.
