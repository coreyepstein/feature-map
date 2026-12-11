# Feature Record Format

A feature record is one plain-markdown file with YAML frontmatter at:

- **Single-repo workspace:** `.feature-map/features/<area>/<id>.md`
- **Multi-repo workspace:** `<map_dir>/features/<area>/<id>.md` (configured via `feature-map.yaml`)

`id` is `<area>.<name>`, lowercase, stable, and never reused. `id` must match the filename stem, and `area` must match the parent folder name.

This format ties each feature to its code (`paths`), how users reach it (`surfaces`), the real checks that prove it works (`checks`), its lifecycle state (`status`), and its latest check run (`last_check`).

## Core fields

| Field | Shape | Meaning |
|---|---|---|
| `paths` | list of `{repo, prefix}` (in single-repo mode `repo` may be omitted: `{prefix}` or `"src/..."`) | Where the feature's code lives. `prefix` is a folder ending in `/` or a single file, relative to the repo root. A changed file belongs to the feature when its path starts with a prefix (longest prefix wins). |
| `surfaces` | list; each entry is a channel word or `{kind, name}` | How someone reaches the feature. Channel words include `web`, `api`, `cli`, `mobile`, `desktop`, `skill`, `hook`, `bot`, `job`. Named entries use `{kind, name}` where `kind` is one of `command`, `route`, `screen`, `skill`, `hook`, `flag`, `job`, `other`. |
| `checks` | list of `{name, run}`, or the literal `none` | Real end-to-end runs, canaries, and soaks that prove the feature works against real services. `name` says what it proves. `run` is the command or workflow path (for example `.github/workflows/checkout-canary.yml`). |
| `status` | one word | `idea`, `in-build`, `live`, `unverified`, `retired`, or `internal`. |
| `last_check` | `{result, at, by, evidence}` | Most recent check run. `result` is `pass` or `fail`. `at` is UTC (`2026-12-05T14:00:00Z`). `by` is the actor or bot that ran it. `evidence` is an optional `http(s)` URL (signed URLs and credentials are rejected). Write it with `feature-map record-check` or `feature-map sync-checks`. |

## Standard metadata fields

| Field | Meaning |
|---|---|
| `id`, `name`, `area` | Identity. `id` matches the filename stem; `area` matches the parent folder name. |
| `owner` | Named person or team slug, or `unknown`. |
| `primary_repo`, `repos` | Repository slug(s) where the feature lives. Auto-inferred in single-repo mode. |
| `files` | Optional short list of key entry points (`repo:path` or `path` in single-repo mode). |
| `depends_on` | List of other feature ids this feature depends on. |
| `runs_on` | Optional list of resource ids from `<map_dir>/resources/<id>.yaml` this feature runs on. |
| `aliases` | Other names, commands, or legacy terms people use for the feature. |
| `shared_paths` | Optional list of `{repo, prefix}` entries this feature uses without owning. Never claims ownership; surfaces as "also used by" on the owner's feature card. |
| `projects` | Optional list of active project slugs touching this feature. |
| `merged_into` | On a `retired` record merged into another, the id of the live replacement record. |
| `verified_at`, `verified_commit` | Date (`YYYY-MM-DD`) and `repo@sha` when the record was last verified against the default branch. |

## Status values

| Value | Meaning |
|---|---|
| `idea` | Planned or proposed. No code on the default branch. |
| `in-build` | Code is landing, but the feature is not finished or not released. |
| `live` | Released, and `last_check.result` is `pass`. |
| `unverified` | Code is on the default branch, and either `checks` is `none` or no passing run is recorded. |
| `retired` | Code is gone or the feature was removed. Keep the file; never delete it. |
| `internal` | Internal-only capability. |

A record retired because it was merged into another carries `merged_into: <id>`, `paths: []`, and `checks: none`.

## Optional runtime resources

Drop YAML files in `<map_dir>/resources/<id>.yaml` to map services, databases, apps, infrastructure, or packages alongside features:

```yaml
id: postgres-primary
name: Primary Postgres
kind: database # service | database | app | infra | package
repo: billing-api
desc: Stores checkout sessions, invoices, and webhook events.
depends_on: []
```

Features link to resources with `runs_on: [postgres-primary]`.

## Recording a check result

Run `feature-map record-check` after a real check run completes:

```bash
feature-map record-check billing.checkout "checkout staging canary" pass \
  --evidence https://github.com/acme/billing-api/actions/runs/123456 \
  --by ci-canary \
  --reindex
```

Status transition rule:

| Result | Status before | Status after |
|---|---|---|
| `pass` | `unverified` | `live` |
| `fail` | `live` | `unverified` |
| either | `retired`, `idea`, `in-build`, `internal` | unchanged |

`record-check` refuses with a non-zero exit (writing nothing) when:
- the feature id is unknown or invalid
- the record does not list a check with that name, or has `checks: none`
- `--evidence` is not an `http` or `https` URL
- `--evidence` carries credentials (`user:pass@`), signed query parameters (`X-Amz-Signature`, `token`, `sig`, `key`, etc.), or secret-shaped strings
- the record file is a symlink or resolves outside `features/`

## Security invariant: what never goes in a record

Records are plain files committed to git and indexed for AI agents. Never write:
- credentials, API keys, tokens, private keys, or secret names
- internal hostnames, private IP addresses, or connection strings
- signed URLs or environment variable values

`feature-map validate`, `feature-map annotate`, `feature-map record-check`, and `feature-map index` automatically reject or redact secret-shaped text.

## Multi-repo configuration (`feature-map.yaml`)

For multi-repo workspaces, place `feature-map.yaml` at the workspace root:

```yaml
title: Acme Platform
map_dir: .feature-map
github_org: acme
repos:
  web-app:
    path: ./repos/web-app
    github: acme/web-app
  billing-api: ./repos/billing-api
authors:
  alice@acme.com: alice
  bob@acme.com: bob
ignore:
  - "*_generated.rs"
```

## Worked examples

### Single-repo feature (omitting `repo:` in `paths:`)

```yaml
---
id: auth.session
name: Cookie session auth
area: auth
status: live
owner: alice
surfaces:
  - "web"
  - kind: route
    name: "POST /v1/auth/login"
paths:
  - prefix: "src/auth/"
checks:
  - name: "auth staging canary"
    run: "in web-app: .github/workflows/auth-canary.yml"
last_check:
  result: pass
  at: "2026-12-05T14:00:00Z"
  by: "github-actions"
  evidence: "https://github.com/acme/web-app/actions/runs/123456"
depends_on: []
---

# Cookie session auth

Authenticates users and manages signed HTTP-only session cookies.
```

### Multi-repo feature with shared consumer

```yaml
---
id: billing.checkout
name: Hosted checkout
area: billing
status: unverified
owner: bob
primary_repo: web-app
repos:
  - web-app
  - billing-api
surfaces:
  - "web"
  - "api"
  - kind: route
    name: "POST /v1/checkout/sessions"
paths:
  - repo: web-app
    prefix: "src/features/checkout/"
  - repo: billing-api
    prefix: "src/handlers/checkout.ts"
shared_paths:
  - repo: web-app
    prefix: "src/auth/"
checks: none
depends_on:
  - auth.session
runs_on:
  - postgres-primary
---

# Hosted checkout

Creates hosted checkout sessions and redirects customers to complete payment.
```
