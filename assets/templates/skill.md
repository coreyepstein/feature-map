---
name: feature-map
description: Query, validate, update, and record check results on this repository's plain-markdown feature map.
---

# Feature Map

This workspace keeps one plain-markdown record per product feature under `.feature-map/features/<area>/<id>.md` (or the directory configured in `feature-map.yaml`).

## Quick commands

- Look up owning feature for a file: `feature-map which <path>` (or `feature-map which <repo> <path>` in multi-repo mode)
- Search features by id, keyword, surface, or path: `feature-map search "<query>"`
- Check health counts: `feature-map health`
- Update paths, status, owner, or notes atomically:
  `feature-map annotate <feature-id> --add-path <prefix> --note "<what changed>" --reindex`
- Record a real end-to-end check run:
  `feature-map record-check <feature-id> "<check-name>" pass|fail --evidence <https-url> --by <actor> --reindex`
- Validate every record and rebuild the index:
  `feature-map validate --reindex`
- Audit claimed paths against git or a PR:
  `feature-map audit --paths` or `feature-map audit --pr owner/repo#123 --strict`

## Rules

1. Never put secrets, credentials, internal hostnames, private IPs, or signed URLs in a feature record.
2. Only set `status: live` after a real end-to-end check passes and is recorded with `feature-map record-check`.
3. Never list unit tests or mocked tests in `checks:`; use `checks: none` and `status: unverified` when no real end-to-end check exists yet.
4. Keep records retired (never delete them) and point `merged_into:` at the replacement record when consolidating features.
5. After editing feature records or renaming/deleting claimed files, run `feature-map validate --reindex`.
