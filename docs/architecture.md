# Scribe Architecture

Scribe is the forge integration layer for the Styrene stack. It provides bidirectional sync between git forges (GitHub, Forgejo, GitLab) and the local development environment, with optional deep integration into Codex vaults for task management.

## Crate Structure

```
scribe/
├── crates/
│   ├── styrene-forge/           # Shared forge API contract (3 deps)
│   │   └── src/lib.rs           # ForgeClient trait, ForgeError, data types
│   ├── scribe/                  # Core library
│   │   ├── src/
│   │   │   ├── auth/            # OAuth2 device flow, token store
│   │   │   ├── clients/         # GitHub + Forgejo REST implementations
│   │   │   ├── codex_bridge.rs  # Vault file I/O (codex feature only)
│   │   │   ├── credential.rs    # Git credential helper protocol
│   │   │   ├── engagement.rs    # Partnership/Engagement/RepoBinding
│   │   │   ├── forge.rs         # Re-exports styrene-forge + error helpers
│   │   │   ├── mapper.rs        # ForgeIssue ↔ Task mapping (codex feature only)
│   │   │   ├── mirror.rs        # Repo mirror coordination (types only)
│   │   │   ├── runtime.rs       # Top-level coordinator
│   │   │   ├── store.rs         # Config (TOML) + sync state (SQLite)
│   │   │   └── sync.rs          # Forge-native sync engine
│   │   └── Cargo.toml           # codex-models is optional dep
│   └── scribe-agent/            # Omegon extension binary
│       ├── manifest.toml        # Extension metadata + secret declarations
│       └── src/
│           ├── main.rs          # CLI modes: extension, auth, credential-helper
│           └── extension.rs     # 7 tools wired to ScribeRuntime
```

## Dependency Graph

```
styrene-forge (serde, chrono, thiserror)
  ForgeClient trait, ForgeError, ForgeResult
  ForgeEndpoint, ForgeKind, ForgeIssue, ForgeRepo
  IssueState, ListOpts, CreateIssue, UpdateIssue

codex-models (serde, toml, chrono, uuid, anyhow)
  Task, TaskId, BoardId, Priority, TaskStatus, DecayRate
  task_file: serialize/parse task markdown

styrene-forge ◄── scribe (always)
codex-models  ◄── scribe (optional, feature = "codex", default on)

omegon-extension ◄── scribe-agent
scribe           ◄── scribe-agent
```

No circular dependencies. No runtime coupling between scribe and codex. Files and shared types are the only interface between them.

## Feature Gate

```toml
[features]
default = ["codex"]
codex = ["dep:codex-models"]
```

Without `codex`: scribe operates as a pure forge tool. Issue listing, sync state in SQLite, auth, credential helper all work. No task file I/O, no codex-models dependency.

With `codex` (default): full pipeline including task markdown file writes, conflict detection, backfill, and push.

## Sync State Machine

### Per-Issue Lifecycle

Every forge issue that scribe tracks has one `IssueMap` row in `sync.db`:

```
┌─────────┐   CreateLocal    ┌──────────┐  UpdateLocal   ┌──────────┐
│ Unknown │ ──────────────►  │  Mapped  │ ────────────►  │  Mapped  │
│         │                  │ hash=abc │                 │ hash=def │
└─────────┘                  └──────────┘                 └──────────┘
```

- **Unknown → Mapped:** New issue found on forge. UUID assigned, hash computed, IssueMap stored. With codex: task file written.
- **Mapped, hash matches:** No-op. Issue unchanged since last sync.
- **Mapped, hash differs:** UpdateLocal. With codex: conflict-aware write (mtime check). Hash updated only if write succeeds.

### Sync Cycle

Each call to `scribe_sync_issues` runs four phases:

```
1. PULL ──────────────────────────────────────────────────────
   list_issues() from forge API
   For each issue:
     not in maps → SyncOp::CreateLocal (new UUID, hash, map stored)
     in maps, hash matches → skip
     in maps, hash differs → SyncOp::UpdateLocal

2. BACKFILL (codex only) ────────────────────────────────────
   For each IssueMap where task file is missing on disk:
     fetch open issues (1 API call)
     if any still missing → fetch closed issues (1 more call)
     write task files, update hashes
   Fires automatically when codex_vault_root is newly configured.
   After first run, all files exist → no-op on subsequent syncs.

3. PUSH (codex only) ────────────────────────────────────────
   Read all task files from vault.
   For mapped tasks only (not codex-native tasks):
     extract (title, body, state, tags) from Task
     update_issue() on forge
     update hash in map

4. REPORT ───────────────────────────────────────────────────
   Return JSON with pull_operations, push_operations,
   tasks_written, backfilled counts per repo.
```

### Conflict Detection

When a forge issue changes and the local task file was edited by the user in codex:

```
Forge issue updated
  → pull detects hash mismatch → UpdateLocal
    → write_task_if_unchanged checks file mtime vs last_synced
      → mtime > last_synced: file was edited locally
        → SKIP write (user edit preserved)
        → hash NOT updated (forge change retried next cycle)
      → mtime <= last_synced: file unmodified
        → write forge content
        → hash updated
```

The conflict stays visible (hash mismatch persists) until either the user's local edit is pushed to the forge (reconciling the difference) or the forge issue is updated again with content matching the local version.

## Token Resolution

Every forge API call resolves credentials through a three-tier chain:

```
resolve_token(endpoint)
  │
  ├─ 1. bootstrapped_secrets[token_name]
  │     Source: omegon SecretsManager via bootstrap_secrets RPC
  │     Available: extension mode only
  │     Security: filtered to ACCEPTED_SECRETS, Zeroizing<String>
  │
  ├─ 2. token_store.get_token(host)
  │     Source: ~/.scribe/tokens.json (OAuth2 cached tokens)
  │     Host normalization: api.github.com → github.com
  │     Expiry-aware: expired tokens return None
  │
  └─ 3. env::var(token_name)
        Source: environment variable
        Available: standalone CLI mode only (disabled in extension mode)
```

Extension mode (inside omegon) disables the env var fallback. Omegon's `env_clear()` on spawn means the extension process has a clean environment — secrets only arrive via the bootstrap RPC pipe.

## Omegon Integration

### Extension Lifecycle

```
omegon spawns scribe-agent (env_clear'd process)
  │
  ├─ RPC: get_tools → 7 tool definitions returned
  │
  ├─ RPC: bootstrap_secrets { "GITHUB_TOKEN": "ghp_..." }
  │     filtered to ACCEPTED_SECRETS
  │     sets extension_mode = true
  │     stored as Zeroizing<String> (zeroized on drop)
  │
  └─ Agent turn: LLM calls tools via RPC
       scribe_engagement_status  → config overview + codex hint
       scribe_list_issues        → query forge issues
       scribe_create_issue       → create on forge + IssueMap
       scribe_sync_issues        → full pull/backfill/push cycle
       scribe_log                → work log entry (SQLite)
       scribe_timeline           → recent work log entries
       scribe_forge_status       → health + auth status per forge
```

### Secret Declaration

`manifest.toml`:

```toml
[secrets]
required = []
optional = ["GITHUB_TOKEN", "SCRIBE_GITHUB_CLIENT_ID", "FORGEJO_TOKEN"]
```

Omegon resolves these via its recipe system (`keyring`, `env`, `cmd`, `file`, `vault`) and delivers them over the pipe. Scribe never touches the keychain or vault directly.

### Redaction

All secret values are redacted from tool output by omegon's Aho-Corasick automaton. If a forge API response accidentally contains a token, omegon strips it before the LLM sees it.

## Codex Integration

### Interface: Files on Disk

Scribe and codex communicate exclusively through markdown files in the vault:

```
~/codex-vault/
  .codex/projects/myrepo/tasks/
    550e8400-e29b-41d4-a716-446655440000.md   ← written by scribe
    7c9e6679-7425-40de-944b-e07fc1f90ae7.md   ← created in codex
```

### File Format

Defined in `codex-models::task_file` (shared crate, single source of truth):

```markdown
+++
id = "550e8400-e29b-41d4-a716-446655440000"
kind = "task"

[data]
title = "Fix login bug"
project = "..."
board = "..."
column = "Backlog"
priority = 3
status = "todo"
tags = ["bug", "auth"]
external_refs = ["https://github.com/org/repo/issues/42"]
+++

Users can't log in on Safari. Steps to reproduce: ...
```

### Provenance

Tasks synced from a forge have `external_refs` containing the forge issue URL. Codex's `ExternalRef` parser recognizes GitHub/Forgejo URLs and renders them as provider badges in the UI.

Tasks created natively in codex have no `external_refs` (or only non-forge URLs). The push phase only pushes tasks that already have an `IssueMap` — codex-native tasks are never auto-published to the forge.

### Codex Awareness

Codex does not know scribe exists:
- No import, no dependency on scribe
- Detects new/changed files via its file watcher (`notify` crate)
- Parses task markdown via `codex-models::task_file` (shared)
- Shows tasks on kanban boards, renders external_refs as badges

Scribe does not know codex's runtime state:
- Reads/writes files, does not call codex APIs
- Uses `codex-models` for Task type and serialization only
- Cannot trigger codex reindex (codex does this on its own)

## Three Deployment Modes

### Mode 1: Omegon + Scribe (no codex)

```
Config: no codex_vault_root
State: sync.db only
```

All 7 tools work. Sync tracks issues in SQLite without writing files. Auth, credential helper, work logging all functional. The `engagement_status` tool hints that codex is available.

### Mode 2: Omegon + Scribe + Codex

```
Config: codex_vault_root set per repo binding
State: sync.db + task markdown files in vault
```

Full pipeline: pull → write task files → backfill missing → push mapped changes. Conflict detection protects local edits. Codex shows forge issues as kanban tasks with provider badges.

Transition from Mode 1: add `codex_vault_root` to `scribe.toml`, run `scribe_sync_issues`. Backfill automatically creates task files for all existing tracked issues.

### Mode 3: Codex Standalone

```
codex-agent (19 tools) + scribe-agent (7 tools)
Both loaded as omegon extensions simultaneously.
```

Codex handles documents, graph, design nodes. Scribe handles forge sync. Both read/write to the same vault directory. Codex indexes what scribe writes.

## Authentication

### OAuth2 Device Flow (primary, now)

```bash
scribe-agent auth github
# → displays user code + verification URL
# → polls until authorized
# → stores token in ~/.scribe/tokens.json
# → configures git: credential.helper = !scribe-agent credential-helper
```

Works for GitHub, Forgejo, and any OIDC provider (Keycloak).

### Git Credential Helper

```
[credential "https://github.com"]
    helper = !scribe-agent credential-helper
```

Implements the git-credential protocol. Resolves tokens from the token store. Host allowlist prevents credential injection from malicious remotes.

### Future: GitHub App (Tier 2/3)

Per-org bot identity with fine-grained permissions. JWT-signed → short-lived installation tokens. No personal PATs needed. Fully unattended operation for agents.

### Future: OIDC via Keycloak / Hub

For self-hosted Forgejo. StyreneIdentity derives signing key → mints JWT → Forgejo validates via OIDC discovery. Machine-to-machine only. Test against Keycloak in brutus environment first.

## Security Model

### Token Lifecycle
- Tokens stored with 0600 permissions via atomic write (temp file + rename)
- Directory permissions 0700
- OAuth tokens with metadata (refresh_token, scopes) protected from overwrite by plain tokens
- Erase guards prevent deauth via git credential helper for OAuth tokens
- Expired tokens detected and surfaced with remediation instructions

### Extension Isolation
- Process spawned with `env_clear()` — no secret env vars inherited
- Secrets delivered via JSON-RPC pipe, never env or disk
- `extension_mode` flag disables env var fallback in token resolution
- `ACCEPTED_SECRETS` filter drops unknown keys from bootstrap
- Secret values wrapped in `Zeroizing<String>` (zeroized on drop)
- All secret values redacted from tool output by omegon's Aho-Corasick

### HTTPS Enforcement
- Device flow validates HTTPS on auth/token endpoints (rejects HTTP unless `allow_insecure` for localhost)
- Verification URI domain validated against expected forge host
- Pagination follows `Link` headers only to same-host URLs (prevents auth header leakage)
- Rate limit detection with reset time surfaced in ForgeError

### Forge API
- Typed `ForgeError` enum (NotFound, Unauthorized, Forbidden, RateLimited, Validation, Network, Api)
- `ForgeError::from_status()` maps HTTP codes to structured errors
- Pagination capped at 10 pages (1,000 items) to prevent memory exhaustion
- Rate limit headers logged, hard failure at limit=0

## Configuration

### `~/.scribe/scribe.toml`

```toml
[[forges]]
id = "github"
kind = "github"
base_url = "https://api.github.com"
token_secret = "GITHUB_TOKEN"

[[engagements]]
name = "my-project"
status = "active"

[engagements.forge]
id = "github"
kind = "github"
base_url = "https://api.github.com"
token_secret = "GITHUB_TOKEN"

[[engagements.repos]]
forge_org = "myorg"
forge_repo = "myrepo"
sync_issues = true
# Optional — enables codex task file integration
codex_vault_root = "/path/to/codex-vault"
codex_project_sub_path = ".codex/projects/myrepo"
```

### `~/.scribe/sync.db`

SQLite database with versioned schema (currently v3):
- `issue_task_map` — forge issue ↔ local ID mappings with content hashes
- `work_log` — timestamped work log entries
- `schema_meta` — version tracking for migrations

### `~/.scribe/tokens.json`

OAuth2 token cache with expiry tracking, scope validation, and overwrite protection. File permissions 0600, directory 0700.

## Design Documents

- `../omegon/design/forge-integration.md` — full architectural spec including identity strategy, hub integration, and agent composition recipes
