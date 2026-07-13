+++
id = "aef5caf6-93c9-4089-a8df-4992b80cc742"
kind = "design_node"
title = "Flynt, Omegon, and Auspex Integration Boundaries"
tags = ["design", "integration", "flynt", "omegon", "auspex"]

[data]
title = "Flynt, Omegon, and Auspex Integration Boundaries"
status = "exploring"
issue_type = "design"
priority = 2
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["ffc9b33a-5402-46ad-9525-a7a8ee1e0bff", "19da03dc-35e0-4301-95ec-9101e040ee8b", "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e"]
open_questions = [
  "Which narrow read-only Auspex projection, if any, is justified after correlation/deep-link handoff proves insufficient?",
]
+++

## Overview

# Flynt, Omegon, and Auspex Integration Boundaries

Define how the surrounding Styrene products consume and contribute work without collapsing their responsibilities.

## Boundaries

- Flynt: single-project knowledge, notes, boards, and repository-local `styrene-work` views; reaches back to Scribe's API for shared engagement context and uses deep links for the full workbench.
- Omegon: execution runtime, OpenSpec, plans, and agent tasks; reaches back primarily through Scribe's MCP server for bounded context and authorized coordination, with HTTP used for durable service integration and command-status recovery.
- Auspex: agent/runtime operations and telemetry; carries Scribe correlation IDs and deep-links, and may consume bounded API/MCP projections without becoming a team project manager.
- Scribe: network-reachable team workbench, cross-repo coordination, provider integrations, shared activity, MCP/API boundary, and authority-routed commands.

## Required contracts

- Shared `styrene-work` IDs, relations, actor identities, and snapshot semantics.
- Scribe HTTP API as the durable product/service boundary and Scribe MCP server as the bounded agent reach-back boundary.
- Deep-link and handoff conventions based on stable Scribe workspace/engagement/work IDs; clients never exchange local absolute paths as global identity.
- Agent actions with explicit service identity, human delegation, workspace authorization, expiry, and dual attribution.
- Offline/local behavior when Scribe is unavailable: local authority continues; shared coordination is visibly stale/unavailable rather than silently forked.

Remove the obsolete assumption that a Codex/Flynt vault is Scribe's canonical UI or storage interface.

## Adversarial Review Findings

- **Finding 1:** ‘Publishes observations’ lacks a transport, authentication, revision, and retry contract.
- **Finding 2:** Offline local operation and eventual association can create duplicate IDs and unauthorized relations unless reconciliation is explicit.
- **Finding 3:** Shared semantic types do not imply shared UI projections; each product needs a bounded view contract.
- **Finding 4:** Agent-created relations and mutations require attribution to both service identity and delegating human.
- **Finding 5:** A reach-back integration can accidentally make local tools unusable when Scribe is down; shared coordination must degrade independently from repository-local operation.
- **Finding 6:** Letting each client invent MCP tools or HTTP mappings would create semantic drift. Scribe owns the schemas, versioning, authorization, and conformance fixtures.

## Reach-back integration decision

Coordination is initiated from the product currently holding operator context. Flynt, Omegon, and Auspex call Scribe; Scribe does not scrape their stores, mount their repositories, or treat their local databases as a synchronization substrate.

### Ownership and contribution flow

- Scribe owns engagement membership, cross-authority relations, annotations, attention state, and coordination audit.
- A local plan, OpenSpec change, execution, or Markplane artifact remains owned by its local authority. The client sends a typed reference containing authority, stable local/native ID, revision/provenance, canonical deep link, and optional bounded summary.
- Scribe validates the caller's workspace and target visibility before creating a Scribe-owned relation. The relation never copies authority or grants access to the local object.
- Human UI actions may use HTTP directly. Agent-mediated actions use MCP with a delegated grant; both converge on the same use case and audit record.
- Scribe returns its relation/engagement ID and correlation ID. Clients may persist those opaque identifiers locally for navigation and later reconciliation.

### Delegation ownership

- Scribe owns grant creation, approval, inspection, revocation, and audit because it owns workspace membership and evaluates every MCP request. The operator-facing approval UI and API live in Scribe administration.
- Omegon may initiate a grant request and deep-link the operator to Scribe, but it cannot self-approve, silently refresh, broaden, or revoke workspace authority. It stores only the resulting bounded grant through its secret substrate.
- v0.x grants are read-only, expire within one hour, and are scoped to one service subject, workspace, allowed resources/tools, and optional engagement/repository set. An Administrator approves them; a Member may be recorded as delegator only after a later policy explicitly permits it.
- Scribe exposes immediate revocation and active-grant inventory. Grant secrets are shown/delivered once, stored hashed by Scribe, never rendered into logs or model context, and never reused as browser sessions.

### Product-specific affordances

**Flynt**

- Reads a bounded engagement/work projection through HTTP when showing shared context beside repository-local material.
- Opens Scribe web deep links for administration, broad search, and conflict resolution.
- Does not materialize Scribe work as Flynt tasks by default and does not require Scribe for notes, boards, or local work.

**Omegon**

- Discovers Scribe MCP resources/tools only when an operator has configured the server and granted workspace access.
- Uses MCP to get engagement context, search bounded work, explain attention, associate an OpenSpec change/execution with an engagement, and later submit gated commands.
- Does not receive standing human credentials or implicit administrator authority. A plan/session is not itself delegation.
- On transport loss after a command, resolves outcome through the command correlation/idempotency endpoint rather than repeating the tool call blindly.

**Auspex**

- v0.x carries Scribe engagement/work/correlation links with runtime evidence and navigates operators to Scribe.
- It does not consume general Scribe API/MCP resources initially. A narrowly defined read-only projection may be added only after link handoff proves insufficient for a concrete operations workflow.
- Direct activity ingestion remains deferred until a concrete operational workflow requires it; Auspex does not become an alternate coordination ledger.

### Offline and revocation behavior

- Local product functions continue without Scribe. Shared context displays the last observation time and an unavailable/stale marker.
- v0.x does not queue MCP tool calls or shared-state contribution envelopes. Failed reach-back remains local and visibly unassociated; the operator retries after reconnecting and reauthorization. A future offline contribution type requires its own typed contract, idempotency key, expected target revision, expiry, and visible pending/review state.
- Revocation invalidates the grant immediately. Queued contributions cannot replay under revoked credentials and require fresh human authorization.
- Local caches are convenience projections and may be discarded; Scribe remains authoritative for shared coordination.

### Deep links

Canonical shared links are HTTPS Scribe URLs containing opaque workspace plus engagement/work IDs. Product-specific URI schemes may wrap those links for convenience but are not canonical identity. Repository/native URLs remain alongside Scribe links for authority-native navigation.

## Resolved decisions

- Coordination is reach-back from Flynt, Omegon, and Auspex to Scribe.
- HTTP is the durable integration contract; MCP is the primary bounded agent affordance.
- Scribe never requires filesystem/database access to client-local state.
- Scribe owns shared relations; referenced local objects retain their original authority.
- Local operation survives Scribe outage; only shared coordination degrades.
- Scribe owns the operator-facing MCP grant approval/revocation UI and API; Omegon may request and deep-link but never self-approve authority.
- Auspex begins with correlation/deep-link handoff and no general Scribe API/MCP consumption.
- No MCP tool call or shared-state contribution queue ships in v0.x.
- HTTPS Scribe links with opaque IDs are canonical; local paths are not cross-product identity.

## Open Questions

- Which narrow read-only Auspex projection, if any, is justified after correlation/deep-link handoff proves insufficient?
