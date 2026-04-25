# CLAUDE.md

Development guidance for Scribe — the Styrene forge sync engine.

## What This Is

**Scribe** is the forge integration layer for the Styrene stack. Bidirectional sync between Codex vaults and git forges (GitHub, Forgejo, GitLab), engagement tracking for multi-repo work streams, OAuth2 authentication, and git credential management.

Codex is optional — scribe works as a pure forge tool with omegon, and gains vault task file integration when codex is present.

## Architecture

See `docs/architecture.md` for the full state machine, integration boundaries, security model, and deployment modes.

### Crate Layout

```
scribe/
├── crates/
│   ├── styrene-forge/       # Shared forge API contract (ForgeClient trait, types)
│   ├── scribe/              # Core library
│   │   ├── auth/            # OAuth2 device flow, token store
│   │   ├── clients/         # GitHub + Forgejo REST clients
│   │   ├── codex_bridge.rs  # Vault file I/O (codex feature only)
│   │   ├── credential.rs    # Git credential helper
│   │   ├── mapper.rs        # ForgeIssue ↔ Task (codex feature only)
│   │   ├── sync.rs          # Forge-native sync engine
│   │   ├── runtime.rs       # Tool implementations
│   │   └── store.rs         # Config (TOML) + sync state (SQLite v3)
│   └── scribe-agent/        # Omegon extension binary
│       ├── manifest.toml
│       └── src/             # 7 tools + CLI modes
```

### Feature Gate

```toml
[features]
default = ["codex"]
codex = ["dep:codex-models"]
```

Without codex: pure forge operations, sync state in SQLite only.
With codex (default): task markdown files, conflict detection, backfill, push.

### Key Design Decisions

- **Files are the interface** between scribe and codex — no runtime coupling
- **`codex-models`** is the shared vocabulary (Task type, task_file serialization)
- **`styrene-forge`** is the shared API contract (ForgeClient trait, typed errors)
- **Sync engine operates on ForgeIssue** directly — codex mapping is a layer on top
- **Extension mode disables env var fallback** — secrets only via omegon bootstrap RPC
- **Conflict detection via mtime** — local edits preserved, forge changes retried

## Commands

```bash
cargo check                              # Type check (default features)
cargo check --no-default-features        # Type check (forge-only, no codex)
cargo build                              # Build all crates
cargo test                               # Run unit tests (49 scribe + 6 styrene-forge)
cargo test -p scribe --test github_smoke -- --ignored  # GitHub integration tests
```

## Config

Scribe looks for `$SCRIBE_DATA_DIR/scribe.toml` or `~/.scribe/scribe.toml`.
See `github-config.toml` and `example-config.toml` for examples.

## Related

| Component | Relationship |
|-----------|-------------|
| **codex-models** | Shared Task type + task_file serialization |
| **styrene-forge** | Shared ForgeClient trait + forge data types |
| **Codex** | Reads task files scribe writes; no import dependency |
| **Omegon** | Loads scribe-agent as extension; delivers secrets via RPC |
| **Auspex** | Orchestrates omegon agents that use scribe |
| **Styrene Hub** | Forgejo runs as hub sidecar; scribe coordinates sync |

## Design Doc

Full architectural spec: `../omegon/design/forge-integration.md`
