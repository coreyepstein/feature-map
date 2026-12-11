---
id: observability.incident-timeline
name: "Automated Incident Timeline"
area: observability
status: unverified
owner: priya
primary_repo: meridian-web
repos:
  - meridian-web
surfaces:
  - "web"
  - kind: screen
    name: "/observability/incidents"
paths:
  - repo: meridian-web
    prefix: "app/observability/incidents/"
checks:
  - name: "observability-incident-timeline-canary"
    run: "in meridian-web: pnpm test:e2e -- tests/e2e/observability.incident-timeline.canary.spec.ts"
depends_on:
  - observability.error-grouping
runs_on:
  - app-meridian-console
  - db-clickhouse-telemetry
verified_at: "2026-12-10"
verified_commit: "meridian-web@3b96c09"
---

# Automated Incident Timeline

Correlates recent deploys, canary flips, and alert pages into one chronological event timeline view.
