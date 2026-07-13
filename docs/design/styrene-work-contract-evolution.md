+++
id = "ffc9b33a-5402-46ad-9525-a7a8ee1e0bff"
kind = "design_node"
title = "Styrene Work Contract Evolution for Scribe"
tags = ["design", "styrene-work", "contracts"]

[data]
title = "Styrene Work Contract Evolution for Scribe"
status = "resolved"
issue_type = "design"
priority = 1
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["558e2f46-63d5-4b59-9b00-9090c2325ec4"]
open_questions = []
+++

## Overview

# Styrene Work Contract Evolution for Scribe

Specify the provider-neutral contracts Scribe needs from `styrene-work` before either repository declares a stable consumer contract.

## Required investigations

- Extensible authority identity: normalized authority kind plus concrete provider/instance/workspace identity.
- Stable actor references for humans, teams, bots, and agents across provider-local identities.
- Work-kind and facet coverage for issues, pull requests, reviews, checks, builds, releases, deployments, specifications, incidents, and executions.
- Explicit mirror, equivalence, duplicate, supersession, and canonical-object semantics.
- Mutation command envelopes with capability checks, expected revisions, idempotency keys, actor provenance, and conflict results.
- Pagination, cursors, incremental refresh, source watermarks, rate-limit state, and durable last-known-good snapshots.
- Event/change feed contracts alongside immutable snapshots.
- Versioned serialization fixtures and cross-language projections.

Scribe must contribute general contracts upstream rather than hiding incompatible shadow types in this repository.

## Adversarial Review Findings

- **Finding 1:** The existing closed authority enum cannot route mutations to concrete installations and is a release blocker.
- **Finding 2:** Actor identity, tenancy/workspace scope, tombstones, deletion, confidentiality, and visibility were missing from the contract list.
- **Finding 3:** Snapshot generation is not enough for resumable clients; stable cursors and retention semantics are required.
- **Finding 4:** Mirror/equivalence must not collapse distinct provider objects or create ambiguous canonical ownership.
- **Finding 5:** Provider-neutral mutation semantics may be impossible for some operations; adapters need capability-specific native commands or explicit degradation.

## Minimal Gate 1 contract

Gate 1 changes `styrene-work` only where the Forgejo read slice cannot be expressed correctly. It does not attempt to standardize every future provider object or mutation.

### Normative core versus facets

The normative core contains only fields required for identity, authorization scope, authority routing, lifecycle display, provenance, and stable querying:

- `WorkId`
- workspace scope
- concrete authority reference
- origin/source reference
- work kind
- title
- normalized lifecycle plus native state
- actors in core roles such as author and assignee
- external/native references
- capabilities
- provenance, revision, observation time, and inferred-field markers
- tombstone/deletion state

Provider-specific data that cannot be interpreted consistently belongs in versioned typed facets or extension payloads. For the first slice, Forgejo label IDs/colors and provider payload details remain in a Forgejo facet; they do not expand the neutral core.

### Concrete authority identity

Replace routing through the closed authority enum alone with a concrete reference:

```rust
pub struct AuthorityRef {
    pub kind: AuthorityKind,
    pub instance: AuthorityId,
}

pub enum AuthorityKind {
    Repository,
    Lifecycle,
    ExecutionRuntime,
    TaskServer,
    Forge,
    Scribe,
}
```

`AuthorityId` is an opaque, stable identifier assigned when an installation/source is registered. Display URL and provider kind are descriptor metadata, not identity. Two Forgejo installations are distinct authorities even if they share a hostname later in their lifetime.

### Workspace scope

Every source snapshot and work item exposed to Scribe carries a `WorkspaceId`. A `WorkSnapshot` is one workspace-scoped, access-filtered projection. Cross-workspace aggregation occurs only in an explicitly authorized higher-level service; it is not an implicit query over one snapshot.

This duplicates neither provider ownership nor repository identity. It identifies the Scribe security boundary in which an observation may be disclosed.

### Actor references

```rust
pub struct ActorRef {
    pub authority: AuthorityRef,
    pub subject: String,
    pub kind: ActorKind,
    pub display: Option<String>,
}
```

`subject` is the provider-issued immutable identifier where available. Username and email are display/alias metadata and never identity keys. Human, team, bot, service, and agent kinds are distinct. Cross-provider person equivalence is a Scribe identity-link relation, not an implicit merge in `styrene-work`.

### Work IDs and tombstones

- Provider work IDs are deterministic from concrete authority, repository identity, object kind, and immutable native object ID.
- Local/Scribe-owned IDs use ULIDs under Scribe authority.
- Rename or repository transfer updates locators/descriptors without changing a native-object `WorkId` when the provider preserves immutable IDs.
- A source emits a tombstone when an object is confirmed deleted or permanently inaccessible after authoritative reconciliation.
- Tombstones preserve ID, authority, last revision, observed time, and deletion reason; they remove content not required for referential integrity.
- Reappearance with the same immutable provider ID restores the item as a new revision, not a new WorkId.
- Unavailability and permission failure are source warnings, not tombstones.

### Source freshness and revisions

Gate 1 adds source watermarks and health sufficient to distinguish current, stale, unavailable, and invalid observations. Each source snapshot records:

- observation start/completion,
- provider cursor or high-water mark when available,
- last successful refresh,
- stale status and reason,
- rate-limit/reset metadata where exposed,
- schema/projection version.

Revision evidence is provider-native when available; otherwise it is an explicit digest over the normalized source payload and marked as such. Consumers must not infer that every revision is a strong compare-and-swap token.

### Relations and access

Relations never grant access to their targets. A workspace projection includes a relation only when the caller may observe both endpoints; otherwise it may expose a redacted dangling-reference count but not target identity. Creation and mutation of relations remain outside the read-only Gate 1 contract.

### Serialization and compatibility

Gate 1 must ship versioned JSON fixtures covering:

- one current Forgejo issue,
- stale last-known-good source,
- unavailable source with no snapshot,
- repository rename/transfer locator change,
- confirmed deletion tombstone,
- actor rename with stable subject,
- two workspaces observing the same provider object without cross-workspace leakage.

The first implementation version remains pre-stable. Breaking changes are permitted until an external Scribe/Flynt/Omegon consumer declares a supported version.

At that first external release, the declared `styrene-work` schema major becomes a supported compatibility line:

- serialized JSON fixtures and public Rust data semantics remain backward-compatible for the supported major;
- additive optional fields and new enum variants are permitted only when consumers are required to preserve/ignore unknown values safely;
- field removal, meaning changes, identity changes, required-field additions, and enum closure require a new schema major;
- Scribe advertises the schema majors it can produce and consume, rejects unsupported majors explicitly, and supports the current major plus the immediately previous major for at least one Scribe minor-release cycle;
- deprecation begins only after conformance fixtures exist for both sides of the transition;
- pre-stable facets carry independent versions and cannot silently change the normative core.

This is a compatibility promise for contracts, not an indefinite promise to support every historical server binary or provider behavior.

## Explicit Gate 1 deferrals

- Generic mutation envelopes and native command taxonomy
- Mirror/equivalence canonicalization
- Pull requests, reviews, checks, releases, deployments, incidents, and execution-specific core fields
- Cross-workspace snapshots
- Event-feed resume protocol
- Cross-provider person merging

## Resolved decisions

- The neutral core stays deliberately small; provider richness uses typed/versioned facets.
- Snapshots are workspace-scoped and access-filtered.
- Concrete authority identity combines kind with opaque installation/source identity.
- Work identity uses immutable provider object IDs, not mutable URLs or titles.
- Permission failure is not deletion; only authoritative reconciliation emits tombstones.
- Actor identity uses provider-issued subject identifiers; username/email remain aliases.
- Relations do not confer visibility.
- Gate 1 is pre-stable and read-only; mutation and equivalence semantics are deferred.
- The first external client freezes a supported schema major: additive evolution is constrained, incompatible semantic changes require a new major, and Scribe supports current plus immediately previous major for at least one minor-release cycle.

## Open Questions

None for Gate 1. Reopen only when an external consumer requires a stronger support window than the current-plus-previous-major policy.
