---
id: 2a95d28f-1481-4856-ba31-544f92175f71
title: "External Authorities, Migration, and Downstream Projection"
status: resolved
parent: 12310d63-358d-424c-a679-0f4dcde22ac5
tags: [design, integration, migration, projection]
open_questions: []
dependencies:
  - ffc9b33a-5402-46ad-9525-a7a8ee1e0bff
  - 56333c93-ec63-45c1-82ee-efda08881e59
  - c9a29dd4-be77-418f-be0e-775467936605
related: []
priority: 2
---

# External Authorities, Migration, and Downstream Projection

## Overview

Define how Scribe interoperates with existing work systems without creating competing writable authorities or assuming permanent bidirectional synchronization.

Scribe uses three deliberately separate integration modes:

1. **Observe an enduring authority.** Forge issues attached to active repositories remain provider-authoritative. Scribe continuously observes them, relates them to engagements, and later routes explicit commands to the provider.
2. **Import and cut over.** Legacy coordination systems are migration sources. Scribe imports their useful history through a staged, reviewable process; after explicit cutover, Scribe owns the imported coordination records and the source is frozen, archived, or retained only as reference.
3. **Project downstream.** Optional external bridges may materialize Scribe read projections into reporting or customer-facing systems. Projection is strictly one-way. Destination edits never return to Scribe or another authority.

None of these modes establishes generic object equivalence. Authority, provenance, and direction are explicit for every integration.

## Partnership Evidence

The initial Recro Qrypt and Pryon repositories demonstrate the intended operating shape:

- One engagement spans multiple repositories and sometimes multiple provider systems.
- GitHub issues act as engineering execution packets with dependencies, checklists, acceptance criteria, assignees, and native history.
- Legacy `.scribe` records contain engagement logs, stakeholder interactions, deliverables, repository references, and decisions that do not belong in forge issues.
- Qrypt work referenced a customer-owned Notion board while Recro execution remained in GitHub and repository artifacts.

This supports durable observation of forge-native work, migration of legacy engagement coordination into Scribe, and an optional one-way reporting seam. It does not justify making Notion a native Scribe provider or maintaining two writable coordination systems.

## Enduring External Authorities

An external system remains authoritative only when its native workflow continues to provide concrete operational value. Active forge issues tied to source repositories are the initial case:

- The forge owns issue title, body, native state, comments, labels, assignees, and provider history.
- Scribe stores workspace-scoped observations, freshness, provider revisions, native links, and Scribe-owned engagement relations or annotations.
- Provider mutations use the authority-routed command path; aggregate projections are never edited as an indirect synchronization mechanism.
- Repository or installation removal creates explicit stale/tombstone behavior rather than transferring authority to Scribe.

Adding another enduring provider requires a first-class stack use case and lifecycle commitment. Availability of an API alone is not sufficient.

## Migration and Cutover

Coordination systems that Scribe is intended to replace are import sources, not permanent peers. Examples include legacy Scribe data, Notion boards, spreadsheets, and ad hoc trackers.

Every importer follows the same bounded lifecycle:

1. **Inventory:** enumerate source schemas, records, actors, timestamps, relations, attachments, archived/deleted records, and unsupported content.
2. **Dry run:** produce a deterministic manifest containing proposed mappings, ownership after cutover, omissions, degradation warnings, and ambiguous identities.
3. **Stage:** import into an isolated batch using stable source identifiers. Re-running a batch updates or skips records created by that batch; it never duplicates them.
4. **Validate:** compare counts and representative records; verify required fields, relationships, source links, actor attribution, timestamps, and attachment/reference treatment.
5. **Cut over:** require explicit operator approval, record the accepted manifest and import batch, make imported coordination records Scribe-authoritative, and freeze or archive the old source.
6. **Retain provenance:** preserve source system, native identifier, original URL when available, original timestamps, import batch, and all declared omissions.

The baseline preservation policy is:

- Preserve current records and archived records that remain referentially meaningful.
- Preserve original creation/update timestamps and actor display attribution when available; unresolved actors remain external identities rather than being guessed into Scribe members.
- Preserve comments/activity needed to explain state transitions and decisions when the source exposes them reliably.
- Preserve attachments by durable reference unless an importer has an explicit, verified artifact-ingestion contract.
- Represent deleted records only when the source provides a stable tombstone or when another imported record references them.
- Report unsupported or inaccessible history in the manifest; never imply complete fidelity when the source cannot provide it.

Imports do not continue polling after cutover. A post-cutover rerun is an explicit migration operation with a reviewed manifest, not hidden synchronization, and cannot overwrite newer Scribe-owned changes silently.

## One-Way Downstream Projection

Scribe core exposes provider-neutral, versioned read APIs and, when justified by a concrete consumer, outbound events or webhooks. A separately packaged bridge may use those contracts to update Notion, a customer report, or another presentation surface.

The boundary is strict:

- Scribe core contains no Notion SDK, credentials, schema mapping, rate-limit handling, or destination retry policy.
- A bridge is optional, independently deployed, and may fail without affecting Scribe.
- Projection carries Scribe and native deep links so the destination remains a view rather than a new identity authority.
- Destination-owned fields may be preserved by bridge configuration, but Scribe never observes or interprets them.
- Destination edits never become Scribe commands, forge mutations, work observations, engagement updates, or conflict candidates.
- Source-owned projected fields are refreshed from Scribe; schema drift or write failure is surfaced by the bridge rather than reconciled backward.

HTTP read projections are the initial integration seam. No dedicated projection-plugin ABI or generic synchronization framework is introduced until repeated, evidenced integrations prove the public contracts insufficient.

## Decisions

### Distinguish observation, migration, and projection

**Status:** accepted

Enduring engineering authorities are observed; coordination systems being replaced are imported and cut over; reporting destinations receive one-way projections. These modes do not share implicit write semantics.

### Keep external projection targets outside Scribe core

**Status:** accepted

Notion is not a first-class Styrene affordance. Vendor-specific schemas, credentials, retries, rate limits, and support burden belong to an optional external bridge.

### Downstream projections are one-way only

**Status:** accepted

Presentation destinations are not authorities in the Styrene stack. Their edits never flow back into Scribe or a native provider.

### Prefer import and cutover over perpetual synchronization

**Status:** accepted

Running two writable authorities creates permanent conflict-resolution, identity-mapping, retry, provider-semantic, and support costs. Scribe consolidates engagement coordination instead.

### Use staged, idempotent migration imports

**Status:** accepted

Every import has inventory, dry-run, staging, validation, explicit cutover, deterministic source mappings, and retained provenance.

### Preserve explainable history without claiming impossible fidelity

**Status:** accepted

Importers preserve available records, meaningful archives, timestamps, attribution, decision-relevant activity, references, and stable tombstones. Unsupported or inaccessible history is declared in the reviewed manifest rather than guessed or silently discarded.

## Open Questions

None for the initial architecture. A new enduring provider, richer attachment ingestion, or a dedicated projection ABI requires separately evidenced design work.
