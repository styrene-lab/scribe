+++
id = "38a451a8-34b3-4891-a277-4f6b1ab735ac"
kind = "design_node"
title = "Legacy Migration and Repository Refactor"
tags = ["design", "migration", "refactor", "rewrite"]

[data]
title = "Legacy Migration and Repository Refactor"
status = "exploring"
issue_type = "design"
priority = 1
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["558e2f46-63d5-4b59-9b00-9090c2325ec4", "ffc9b33a-5402-46ad-9525-a7a8ee1e0bff", "d608e746-2624-4f32-ae1a-a35e212bca84"]
open_questions = [
  "Which current APIs, tools, config files, and databases have external consumers in practice?",
  "What evidence determines keep, refactor, rewrite, or delete for each module?",
  "Can the old and new schema safely coexist in one binary during migration?",
  "What is the deprecation date and removal criterion for Codex compatibility?",
]
+++

## Overview

# Legacy Migration and Repository Refactor

Plan an incremental transformation that preserves useful code while retiring architecture tied to Scribe's former sync-engine role.

## Inventory decisions

- Keep/refactor: GitHub and Forgejo HTTP clients, OAuth device flow, token store, credential helper, engagement stable IDs, SQLite migration machinery, typed errors, security protections, and Omegon extension packaging.
- Rewrite: forge issue-only shared contract, issue↔task mapping center, request-driven runtime, configuration-only engagements, and sync database schema.
- Isolate/deprecate: Codex task model dependency, task-file mapper, vault bridge, mtime conflict algorithm, and default `codex` feature.
- Recast: `scribe-agent` as a client of the Scribe application API plus optional local/embedded mode.
- Resolve naming collision between the `styrene-forge` crate and the Styrene Forge product.

## Migration requirements

- Data migration for existing issue maps and work logs.
- Config migration with dry-run and backup.
- Compatibility window for current seven agent tools.
- Feature flags only where they enable staged removal; no permanent dual architecture.
- Repository docs, examples, manifests, CI, packaging, and public metadata updated with each milestone.
- Remove dead compatibility code after migration evidence is complete.

## Adversarial Review Findings

- **Finding 1:** The keep/rewrite list was asserted before a module-by-module dependency, test, and consumer audit.
- **Finding 2:** Maintaining seven old tools while replacing their backing semantics risks accidental permanent dual architecture.
- **Finding 3:** Pre-consumer status may make clean breaks cheaper than migration; migration cost must be justified by observed installations.
- **Finding 4:** The path dependency on sibling Codex is an immediate build/release liability and should be removed from the default graph early.

## Evidence gathered

### Repository and consumer reality

- The Scribe repository has one implementation commit before the design-program commits, no GitHub issues, no CI workflow, no README, no deploy manifests, and no server or web application crate. This is pre-product code, not an installed application line with a demonstrated compatibility burden.
- The current binary is an Omegon extension with seven tools: engagement status, issue list/sync/create, work log/timeline, and forge status. Its state is `~/.scribe/scribe.toml`, `sync.db`, token storage, and optional Codex task files.
- Flynt has already copied and evolved the old local issue/task synchronization path into `flynt-forge`, `flynt-models::engagement`, and Flynt agent tools. It explicitly describes Scribe as “absorbed.” Preserving Scribe’s Codex/Flynt bridge would duplicate an actively maintained single-project implementation.
- Omegon still contains an example Scribe HTTP plugin contract using `.scribe`, `SCRIBE_URL`, engagement summary/log/timeline endpoints, and session-event forwarding. That example is design evidence for a future service API, not evidence that the current seven extension RPC tools are a stable compatibility surface.
- Styrene Hub documents Scribe as the Forge-face integration and upstream-sync application but has no deployed Scribe molecule. The first real deployment can therefore define a clean service contract.

### Decision: compatibility posture

Scribe will make a **clean architectural break with selective data import**, not carry the old runtime as a permanent compatibility layer.

- The current seven extension tools receive a time-bounded compatibility shim only if a real operator is identified before implementation starts; absent that evidence, they may change with the first Workbench release.
- Existing `scribe.toml`, `sync.db`, and work logs are import sources. Import is one-way, dry-run capable, and backup-first. The new service does not dual-write the old schema.
- Codex integration is removed from the default build immediately and then moved out of the core repository or deleted. Flynt owns repository-local forge/task materialization.
- The existing Forgejo/GitHub clients, OAuth/token/credential logic, typed forge errors, stable engagement IDs, and SQLite migration tests are source material subject to extraction tests—not presumed stable APIs.
- The `styrene-forge` crate name is retired or renamed before a public Workbench SDK is published to avoid colliding with the Styrene Forge product identity.

### Module disposition

| Current area | Disposition | Reason |
|---|---|---|
| `clients/github.rs`, `clients/forgejo.rs` | Extract and refactor | Useful HTTP/security behavior; issue-only trait and DTOs are too narrow. |
| `auth/*`, `credential.rs` | Retain for CLI/bootstrap; separate from browser OIDC | Useful local credentials, but not the Workbench session/installation model. |
| `engagement.rs` | Rewrite around workspace-scoped aggregates; import stable UUIDs | Current config object lacks tenancy, invariants, persistence, and provider-installation separation. |
| `store.rs` | Preserve migration techniques, replace schema | Current v3 schema only models issue/task maps and global work logs. |
| `sync.rs` | Retire from core; Flynt remains owner of local issue/task sync | Its bidirectional task-file semantics are not the distributed Workbench read model. |
| `codex_bridge.rs`, `mapper.rs`, Codex dependency | Remove | Obsolete product coupling and sibling path dependency. |
| `mirror.rs` | Retire pending a separate VCS-mirroring decision | Incomplete and overlaps Forgejo’s mirror mechanics. |
| `runtime.rs` | Replace with service/application runtime | Request-driven tool coordinator is not a durable backing application. |
| `scribe-agent` | Later rebuild as an API client or embedded bootstrap utility | Do not make the extension the service boundary. |
| example config files and old docs | Replace; retain migration fixtures if needed | They encode the obsolete product model. |

### Migration gate

Before implementation, inspect only two possible sources of deployed state: operator-provided `~/.scribe` data and any Hub secret/config references. If none exist, ship a schema reset with a documented export path rather than constructing an unused compatibility subsystem.

## Resolved decisions

- Clean break with one-way import, not long-lived dual architecture.
- Flynt owns single-project forge/task synchronization already absorbed from Scribe.
- No current evidence justifies preserving the seven extension tools as stable public API.
- New crates evolve in this repository; legacy modules remain only until extracted behavior has replacement tests.
- Codex leaves the default dependency graph in the first implementation change.

## Open Questions

- Which current APIs, tools, config files, and databases have external consumers in practice?
- What evidence determines keep, refactor, rewrite, or delete for each module?
- Can the old and new schema safely coexist in one binary during migration?
- What is the deprecation date and removal criterion for Codex compatibility?
