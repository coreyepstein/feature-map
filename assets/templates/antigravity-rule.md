---
trigger: always_on
description: Keep the workspace feature map accurate across reads, edits, commits, and PRs.
---

# Feature Map

This workspace tracks features as plain-markdown records under `.feature-map/features/<area>/<id>.md` (or the directory configured in `feature-map.yaml`).

- Before changing unfamiliar code, check ownership with `feature-map which <path>` or `feature-map search "<query>"` (or the `feature-map` MCP server).
- If your change alters a feature's behavior, paths, or surfaces, update its record with `feature-map annotate <id> --note "<what changed>" --reindex`.
- Never write credentials, secret names, internal hostnames, or signed URLs in feature records.
- Only record passing checks with `feature-map record-check` after running the real check.
- Before merging or pushing to `main`, verify with `feature-map validate --reindex` and `feature-map audit --paths`.
