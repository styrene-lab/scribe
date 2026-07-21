+++
id = "38a451a8-34b3-4891-a277-4f6b1ab735ac"
kind = "design_node"
title = "Legacy Migration and Repository Refactor"
tags = ["design", "migration", "refactor", "rewrite"]

[data]
title = "Legacy Migration and Repository Refactor"
status = "resolved"
issue_type = "design"
priority = 1
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["558e2f46-63d5-4b59-9b00-9090c2325ec4", "ffc9b33a-5402-46ad-9525-a7a8ee1e0bff", "d608e746-2624-4f32-ae1a-a35e212bca84"]
open_questions = []
+++

## Overview

# Legacy Migration and Repository Refactor

Plan an incremental transformation that preserves useful code while retiring architecture tied to Scribe's former sync-engine role.

## Inventory decisions

- Keep/refactor: GitHub and Forgejo HTTP clients, OAuth device flow, token store, credential helper, engagement stable IDs, migration testing patterns, typed errors, security protections, and Omegon extension packaging.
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
- **Finding 4:** The path dependency still points at the pre-rename `../codex` location even though the maintained model now lives at `../flynt/crates/flynt-models`. Repointing it would make Scribe compile, but would preserve the obsolete product coupling; remove it from Scribe's new core instead.

## Evidence gathered

### Repository and consumer reality

- The Scribe repository has one implementation commit before the design-program commits, no GitHub issues, no CI workflow, no README, no deploy manifests, and no server or web application crate. This is pre-product code, not an installed application line with a demonstrated compatibility burden.
- The current binary is an Omegon extension with seven tools: engagement status, issue list/sync/create, work log/timeline, and forge status. Its state is `~/.scribe/scribe.toml`, `sync.db`, token storage, and optional Codex task files.
- Flynt—the renamed and actively maintained successor to Codex—has already copied and evolved the old local issue/task synchronization path into `flynt-forge`, `flynt-models::engagement`, and Flynt agent tools. It explicitly describes Scribe as “absorbed.” Preserving Scribe’s legacy Codex/Flynt bridge would duplicate an actively maintained single-project implementation.
- Omegon still contains an example Scribe HTTP plugin contract using `.scribe`, `SCRIBE_URL`, engagement summary/log/timeline endpoints, and session-event forwarding. That example is design evidence for a future service API, not evidence that the current seven extension RPC tools are a stable compatibility surface.
- Styrene Hub documents Scribe as the Forge-face integration and upstream-sync application but has no deployed Scribe molecule. The first real deployment can therefore define a clean service contract.

### Decision: compatibility posture

Scribe will make a **clean architectural break with selective data import**, not carry the old runtime as a permanent compatibility layer.

- The current seven extension tools receive a time-bounded compatibility shim only if a real operator is identified before implementation starts; absent that evidence, they may change with the first Workbench release.
- Existing `scribe.toml`, `sync.db`, and work logs are import sources. Import is one-way, dry-run capable, backup-first, idempotent by stable source identity, and completed through explicit cutover. The new service does not dual-write the old schema or continue polling it after cutover.
- Codex integration is removed from the default build immediately and then moved out of the core repository or deleted. Flynt owns repository-local forge/task materialization.
- The existing Forgejo/GitHub clients, OAuth/token/credential logic, typed forge errors, stable engagement IDs, and migration-test patterns are source material subject to extraction tests—not presumed stable APIs.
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

### Consumer and state audit — Gate 0 evidence

The audit found no release or installed-state burden requiring runtime compatibility:

- The repository has no tags, GitHub releases, secondary branches, CI, package publication for `scribe`, or deployed Hub molecule.
- The only local `~/.scribe` database is schema v3 with **zero issue maps and zero work logs**; its config contains one GitHub endpoint and no active engagements.
- No other local Rust crate depends on this repository's `scribe` package.
- Omegon references either historical `scribe-rpc` examples or a hypothetical HTTP plugin contract; none consume the current extension RPC schema as a released dependency.
- Hub references are roadmap prose for issue synchronization, not deployed configuration.
- Flynt has independently absorbed repository-local engagement/issue synchronization and consumes the separately published `styrene-forge` 0.1.0 crate from `styrene-rs`.

One important correction emerged: `styrene-forge` cannot simply be renamed or retired from this repository as if Scribe owned the ecosystem crate. Version 0.1.0 is already published from `styrene-rs` and consumed by Flynt. The duplicate crate in this repository must be deleted and Scribe should either consume the published crate temporarily or use provider-private DTOs behind its adapter boundary. Evolution of the public forge contract belongs in `styrene-rs`; evolution of neutral work semantics belongs in `styrene-work`.

### Final migration posture

- **No dual schema:** the new application never opens or writes legacy `sync.db` tables.
- **No compatibility shim:** the seven extension tools are removed/replaced rather than emulated.
- **No general importer in Gate 0:** the audited local database is empty. Preserve a redacted schema-v3 fixture and document manual export; implement an importer only if a non-empty external installation is produced before destructive removal.
- **Immediate build repair:** remove the stale pre-rename `../codex/crates/codex-models` dependency and all default Codex feature coupling in the first code change. Do **not** mechanically repoint it to `../flynt/crates/flynt-models`: Flynt owns local task materialization, while Scribe's new core depends on `styrene-work` and reaches Flynt through API/MCP boundaries.
- **Duplicate contract removal:** delete `crates/styrene-forge` from this workspace after clients are moved to a deliberate dependency boundary; do not publish it from Scribe.
- **Historical examples are not compatibility contracts:** Omegon and Hub documentation will be corrected when their integration nodes enter implementation.

## Gate 0 disposition

Gate 0 is resolved for the known environment. A clean break is authorized. The sole residual risk is undiscovered remote operator state; discovery of such state before schema removal triggers a bounded one-way importer, not dual-write compatibility.

## Resolved decisions

- Clean break with no runtime dual architecture.
- The current seven extension tools are not a stable public API.
- The audited local schema-v3 database contains no user work to migrate.
- Legacy Codex coupling leaves Scribe's build graph in the first implementation change; it is not renamed to `flynt-models`, because Flynt remains an external reach-back client/local authority rather than Scribe's embedded task model.
- The duplicate local `styrene-forge` crate is removed; the published crate remains owned by `styrene-rs` and consumed by Flynt.
- Existing clients and credential code are reusable only after replacement tests establish behavior.
- Legacy module deletion follows extraction tests, not a time-based deprecation window.

## Open Questions

None. Gate 0 uses the audited known environment. A later operator presenting non-empty legacy state receives the bounded one-way import path already defined; that possibility does not block the clean break.
