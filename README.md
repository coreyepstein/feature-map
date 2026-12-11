# feature-map

A living map of product features, ownership, file paths, and check health — stored as plain Markdown files in your repository and wired directly into your coding agents.

`feature-map` is a single, self-contained Rust binary with zero runtime dependencies. It maps source paths to feature records, keeps records in sync with git diffs and GitHub Actions checks, serves a local interactive graph viewer, exposes an MCP server, and runs 7 fast inline hooks across Claude Code, Codex, Cursor, Antigravity, and OpenCode.

## Install

### macOS & Linux

```bash
curl -fsSL https://raw.githubusercontent.com/coreyepstein/feature-map/main/scripts/install.sh | bash
```

Downloads the release tarball from GitHub Releases, verifies its SHA-256 checksum against `SHA256SUMS.txt`, and installs `feature-map` into `~/.local/bin` (override with `FEATURE_MAP_INSTALL_DIR=/usr/local/bin` or `FEATURE_MAP_VERSION=v0.1.0`).

### Windows (PowerShell)

```powershell
irm https://raw.githubusercontent.com/coreyepstein/feature-map/main/scripts/install.ps1 | iex
```

### From source (Cargo)

```bash
cargo install --path .
```

## Quick Start

Initialize a feature map in any git repository:

```bash
feature-map init --example
```

This creates `.feature-map/features/`, writes a starter record, builds `.feature-map/index.json`, and wires hooks, MCP config, and instructions for the coding harnesses detected on your machine (or pass `--harness claude|codex|cursor|antigravity|opencode|all|none`). Running `init` again is idempotent and preserves existing settings.

Common daily commands:

```bash
feature-map which src/auth/login.rs         # Which feature owns this file?
feature-map search "webhook retry"          # Ranked search across IDs, names, paths, body
feature-map health                          # Feature status & check health summary
feature-map validate                        # Enforce schema, invariants, and secret guards
feature-map overlaps                        # Find paths claimed by more than one feature
feature-map view --open                     # Open interactive graph viewer on localhost
```

## Single-Repo vs. Multi-Repo

### Single-repo (default)

Create `.feature-map/` at the root of your repository:

```text
.feature-map/
  features/
    auth/
      auth.login.md
  resources/          # Optional infrastructure/service nodes for `view`
    postgres.yaml
  ignore.yaml         # Optional path exclusions for `sync-diff` and `audit`
  index.json          # Auto-generated deterministic lookup index
```

`feature-map` walks upward from the current working directory (including inside git worktrees) to find `.feature-map/`. In single-repo mode, `paths:` entries can omit `repo:` and automatically default to the repository slug:

```yaml
---
id: auth.login
name: User Login
area: auth
status: live
owner: alice
verified_at: "2026-04-01"
paths:
  - prefix: src/auth/
checks:
  - name: auth-tests
    run: "gh-actions:ci.yml:auth-tests"
---
```

### Multi-repo

Run `feature-map init --multi` (or create `feature-map.yaml` at your workspace root) to map features across multiple repositories:

```yaml
map_dir: .feature-map
github_org: acme
repos:
  web: repos/web
  api: repos/api
authors:
  "Alice Smith": alice
  "alice@acme.com": alice
```

When working inside a git worktree checked out from any mapped repo, `feature-map` resolves the `.git` `gitdir:` pointer back to the parent repository so `which`, `sync-diff`, and hooks stay accurate.

See [FORMAT.md](FORMAT.md) for the complete record schema, `resources/*.yaml` format, `ignore.yaml` syntax, and validation rules.

## Harness Support

`feature-map init` detects installed coding harnesses and merges entries non-destructively (never clobbering existing hooks, rules, or MCP servers):

| Harness | Hooks | MCP Server | Skill / Rule |
| --- | --- | --- | --- |
| **Claude Code** | `.claude/settings.json` (`UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop`) | `.mcp.json` | `.claude/skills/feature-map/SKILL.md` |
| **Codex** | `.codex/hooks.json` (`UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop`) | `.codex/config.toml` | `.agents/skills/feature-map/SKILL.md` + `AGENTS.md` |
| **Cursor** | `.cursor/hooks.json` (`beforeSubmitPrompt`, `preToolUse`, `postToolUse`, `stop`) | `.cursor/mcp.json` | `.cursor/rules/feature-map.mdc` |
| **Antigravity** | `.agents/hooks.json` (`UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop`) | `.agents/mcp.json` | `.agents/rules/feature-map.md` + `.agents/skills/feature-map/SKILL.md` |
| **OpenCode** | `.opencode/plugins/feature-map.ts` (managed plugin) | `opencode.json` | `.opencode/skills/feature-map/SKILL.md` |

## Inline Hooks

All 7 hooks run **in-process** inside `feature-map hook <event>` with no subprocess overhead:

1. **Prompt context (`user-prompt-submit`)** — Searches the user prompt against the index and injects compact `<= 600` byte `<feature-card>` context once per feature per session.
2. **File-edit context (`pre-tool-use`)** — Resolves the target file path (including `Edit`, `Write`, `Read`, `apply_patch`, and shell paths) and injects its owning `<feature-card>` before the edit.
3. **Live validation (`post-tool-use`)** — Validates edited `.feature-map/features/*.md` files immediately and rebuilds `.feature-map/index.json`.
4. **Edit tracking (`post-tool-use`)** — Records edited source paths in per-session state under `${XDG_CACHE_HOME:-~/.cache}/feature-map/sessions/<workspace-hash>/<session-id>/` (`0700`/`0600` permissions on Unix).
5. **Commit sync (`post-tool-use`)** — On `git commit`, runs `sync-diff` and reports unclaimed or drifted paths.
6. **PR merge audit (`pre-tool-use`)** — On `gh pr merge`, audits the PR diff for unmapped files or stale features. Advisory by default; pass `--strict-pr-merge` to block merges with exit code 2.
7. **Check sync (`post-tool-use`)** — On `gh run view` / Actions URL inspection, refreshes `last_check` from GitHub Actions via `sync-checks`.

Every hook fails open (exits `0` on malformed JSON, missing map, or unexpected errors) unless `--strict-pr-merge` explicitly blocks a PR merge.

## MCP Server

Start the stdio JSON-RPC 2.0 server with:

```bash
feature-map mcp
```

### Tools

- `feature_map_search` — Ranked full-text and prefix search over features
- `feature_map_which` — Resolve a repo-relative or absolute file path to owning feature(s)
- `feature_map_get` — Read a feature record by ID
- `feature_map_health` — Overall and per-area status and check health summary
- `feature_map_validate` — Run full schema, invariant, and secret validation
- `feature_map_annotate` — Append an operational note to a feature record (atomic write)
- `feature_map_record_check` — Record a manual or CI check result with evidence URL validation
- `feature_map_audit` — Audit local paths or a PR (`--pr`) for unmapped code and check gaps

### Resources

- `feature-map://index` — The compiled `feature-map-index.v1` JSON index
- `feature-map://feature/<id>` — Individual feature record Markdown

## Interactive Graph Viewer

```bash
feature-map view --open
```

Launches a local HTTP server bound strictly to `127.0.0.1` (with `Host` header validation rejecting non-localhost requests with `403`). Renders features, optional infrastructure resources (`.feature-map/resources/*.yaml`), repositories, and typed edges (`depends_on`, `dependencies`, `runs_on`, `in_repo`, `deploys_from`, `shared_path`) in an interactive Obsidian / Paper constellation UI with `⌘K` search, Blast Radius shockwave tracing, Health and Coverage Gaps lenses, and a guided tour — fully offline with bundled Graphology + Sigma assets and zero CDN requests.

Options: `--port <n>` (`0` picks an ephemeral port and prints it), `--open`, `--title "<name>"`.

### Try the interactive showcase

Explore the included **Meridian Cloud** multi-repo fixture (142 features across 8 product areas, 18 infrastructure resources, and 6 repositories):

```bash
feature-map view --config examples/showcase/feature-map.yaml --open
```

Press `3` (**Blast Radius**) and select **Primary PostgreSQL Cluster** (`db-postgres-primary`) to trace all 42 downstream features across 7 areas (14 direct, 20 via services, 8 transitive), or run `feature-map health --config examples/showcase/feature-map.yaml` from the terminal.

## CLI Reference

| Command | Purpose |
| --- | --- |
| `feature-map init` | Scaffold `.feature-map/` (or `feature-map.yaml` with `--multi`) and wire coding harnesses |
| `feature-map search <query>` | Ranked search across feature IDs, names, areas, paths, and descriptions |
| `feature-map which <path>` | Find the feature(s) owning a file or directory path |
| `feature-map validate` | Validate frontmatter schema, status invariants, path coverage, and secret/symlink guards |
| `feature-map health` | Summarize counts by status, check health, and area (`--json` supported) |
| `feature-map overlaps` | Detect overlapping path prefixes across features |
| `feature-map index` | Build deterministic `.feature-map/index.json` (`feature-map-index.v1`) |
| `feature-map annotate <id> <note>` | Atomically add a timestamped note to a feature record |
| `feature-map record-check <id>` | Atomically update `last_check` (validates evidence links and rejects secrets) |
| `feature-map sync-diff` | Reconcile renamed, deleted, and newly added files against the map |
| `feature-map sync-checks` | Sync `last_check` from GitHub Actions runs via `gh` |
| `feature-map sync-owners` | Infer owners from git log, `CODEOWNERS`, `feature-map.yaml` `authors:`, or `--authors-map` |
| `feature-map audit` | Audit local paths or a GitHub PR (`--pr <num> --strict`) for CI gating |
| `feature-map view` | Launch the localhost interactive feature graph viewer |
| `feature-map hook <event>` | Run inline harness hooks (`user-prompt-submit`, `pre-tool-use`, `post-tool-use`, `stop`) |
| `feature-map mcp` | Run the newline-delimited stdio MCP JSON-RPC 2.0 server |

## Performance

Measured on Apple Silicon (macOS, `cargo build --release`, 100-feature repository with compiled index, 30 runs each including full process spawn and exit):

- **Release binary size:** `4.96 MiB` (`5,196,000` bytes, including the embedded constellation UI, Graphology/Sigma, Geist/Fraunces fonts, and all harness templates)

| Operation | Median | p95 |
| --- | ---: | ---: |
| `hook user-prompt-submit` (emit `<feature-card>`) | 5.04 ms | 5.58 ms |
| `hook user-prompt-submit` (session deduped) | 4.68 ms | 5.35 ms |
| `hook pre-tool-use` (emit `<feature-card>`) | 5.24 ms | 5.66 ms |
| `hook pre-tool-use` (session deduped) | 4.76 ms | 5.14 ms |
| `which <path>` | 4.34 ms | 4.93 ms |
| `health` | 7.50 ms | 8.17 ms |
| `search <query>` | 7.65 ms | 8.48 ms |
| `validate` (100 records) | 11.80 ms | 22.58 ms |
| `index` (100 records, no-op check) | 12.42 ms | 13.84 ms |

## License

MIT — see [LICENSE](LICENSE). Third-party bundled viewer libraries and fonts are listed in [NOTICE](NOTICE).
