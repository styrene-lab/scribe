+++
id = "12310d63-358d-424c-a679-0f4dcde22ac5"
kind = "design_node"
title = "Scribe — Styrene Forge Workbench"
tags = ["design", "epic", "scribe", "forge-workbench"]

[data]
title = "Scribe — Styrene Forge Workbench"
status = "exploring"
issue_type = "epic"
priority = 0
dependencies = []
open_questions = []
+++

## Overview

# Scribe — Styrene Forge Workbench

Transform Scribe from a forge issue-sync extension into the **lab-in-a-box work nucleus for Styrene Forge**. Scribe composes work across the repositories, forges, people, and agents attached to one operator-owned Styrene Hub through `styrene-work`; owns shared coordination state that does not belong in a repository; and integrates tightly with Styrene Forge, Markplane, Signum, Flynt, Omegon, and Auspex without cloning Jira or replacing Forgejo. External coordination systems are consolidated through staged import and explicit cutover rather than perpetual synchronization; optional reporting destinations consume one-way projections outside Scribe core.

The initial product is not an enterprise SaaS and not a general distributed-large-team platform. It serves one lab, one Hub, one administrative trust domain, and a small collaborating team. The contracts preserve authority, workspace scope, revisions, and replaceable storage boundaries so additional Hubs, organizations, workers, and hosted control planes can be added later without a rewrite, but those deployment modes do not shape the first feature set.

## Target outcomes

- A modular-monolith Scribe service that is part of the `styrene-hub` lab nucleus.
- A browser workbench plus versioned HTTP API and first-class read-only MCP server for a small team coordinating several repositories, Forgejo objects, Markplane artifacts, and Omegon activity inside one operator-owned environment. All three surfaces share the same workspace-scoped use cases and provenance.
- Explicit authority, provenance, native lifecycle, revision, and conflict semantics through `styrene-work`.
- Clear repository-local ownership for Markplane, Flynt, and Omegon without making any of them the shared coordination backend.
- Zero dependency on a vendor entitlement service for self-hosted operation.
- Architectural seams—not prematurely implemented enterprise features—for a future outward scale to additional Hubs, organizations, providers, workers, or hosted services.

## Initial operating envelope

The v0.x design optimizes for:

- one Styrene Hub deployment,
- one workspace and administrative trust domain,
- roughly 1–20 human operators,
- tens of repositories rather than thousands,
- Forgejo as the primary forge,
- Markplane as repository-local planning authority,
- PostgreSQL as one small primary and one bounded application connection pool,
- ordinary restart/maintenance windows,
- local-network or intermittently connected operation,
- operator-controlled backups and upgrades.

This is a sizing target, not a hard-coded product license limit. The design must avoid global mutable singletons, authority ambiguity, unscoped rows, and irreversible IDs because those create future rewrite pressure. It need not implement tenant billing, regional replication, horizontal workers, enterprise directory provisioning, custom policy languages, compliance packs, or fleet-wide administration.

## Program constraints

- Preserve useful forge clients, authentication, engagement concepts, migration tests, and extension tooling where sound.
- Make coordination reach-back: Flynt, Omegon, Auspex, and automation call Scribe's network API/MCP boundary for shared state; Scribe does not mount or crawl their local stores. v0.1 MCP is remote Streamable HTTP and read-only; any later stdio support is only a stateless proxy.
- Rewrite the issue↔Codex-task-file architecture rather than preserving it as a product mode. A bounded one-way legacy importer is created only if non-empty deployed state is discovered; broader legacy coordination sources use the same staged inventory, dry-run, validation, and explicit-cutover posture.
- Do not build perpetual bidirectional synchronization with other coordination systems. Enduring forge authorities are observed and commanded explicitly; optional reporting destinations receive one-way projections through separately packaged bridges.
- Do not duplicate Git hosting, pull requests, CI, registry, or repository administration already supplied by Forgejo.
- Do not implement enterprise or hosted-SaaS machinery in anticipation: multi-tenant billing, SCIM, SAML matrices, HA workers, regional replication, arbitrary workflow engines, compliance bundles, and portfolio finance are deferred.
- Preserve future scale through explicit IDs, workspace scope, authority boundaries, event/idempotency contracts, and storage interfaces—not through dormant distributed infrastructure.
- Make security, audit, observability, migrations, backup, and failure recovery first-class because the lab nucleus is real infrastructure, not a disposable prototype.

## Scale trigger policy

A deferred capability enters design only when measured operation demonstrates its trigger:

| Deferred capability | Evidence required before design/implementation |
|---|---|
| Database HA/read replicas | Recovery or availability objectives no longer tolerate one PostgreSQL primary and removable-media restore. |
| Separate workers/queue | Background jobs materially delay API latency or cannot meet reconciliation objectives in one process. |
| High availability | Hub availability objectives no longer tolerate planned restart or single-node recovery. |
| Multi-workspace administration | A second independently administered trust domain is onboarded. |
| Hosted multi-tenancy | A funded hosted-service decision with explicit isolation, billing, support, and data-residency requirements. |
| Enterprise identity | A concrete deployment requires SCIM, SAML, external directory lifecycle, or delegated organization administration beyond Signum/OIDC. |
| Cross-Hub federation | Two autonomous Hubs need shared engagement state while retaining separate authority and intermittent connectivity. |
| Compliance features | A named regulatory/customer obligation defines evidence, retention, and control requirements. |

The default answer to speculative enterprise scope is **defer and preserve the seam**.

## Adversarial Review Findings

- **Finding 1:** The program had breadth but no critical path, release gates, or explicit vertical slice; a roadmap node is required.
- **Finding 2:** The phrase ‘backing application’ was underspecified: Scribe owns team coordination state, while provider-owned work remains external authority.
- **Finding 3:** The original node assumed preservation would be cheaper than replacement without requiring an evidence-based source audit.
- **Finding 4:** Multi-tenant readiness, data classification, and failure-domain boundaries must be designed early even though the first deployment is single-team.

## Architectural posture decision

Scribe is a lab-in-a-box nucleus, not an enterprise SaaS foundation disguised as an MVP. The single-Hub modular monolith is the intended production topology for v0.x and may remain the correct long-term topology for small teams.

The architecture separates four authorities:

- **Markplane** owns repository-local planning artifacts and Git-native project context.
- **Forgejo** owns repositories, issues, pull requests, reviews, checks, releases, and repository administration.
- **Omegon** owns execution sessions, plans, specifications, and runtime evidence.
- **Scribe** owns the shared lab workspace, engagements, cross-authority relations, attention projection, integration health, API/MCP reach-back boundary, and command/audit evidence.

`styrene-work` describes these objects without transferring ownership. Flynt and Auspex consume bounded projections according to their own product roles.

Future scale is protected by opaque stable IDs, workspace-scoped rows, explicit authority, source revisions, idempotent jobs/commands, versioned APIs, and replaceable storage/runtime adapters. Future scale is not protected by shipping a dormant enterprise control plane.

## Resolved decisions

- The modular monolith is a production target, not disposable scaffolding.
- One Hub, one workspace, and one administrative trust domain define v0.x.
- The product optimizes for a small team and tens of repositories.
- Markplane is the repository-local planning authority.
- Scribe remains the shared coordination authority and does not become a generic task database.
- Enterprise capabilities require measured triggers before entering scope.
- Audit, backup, export, identity, administration, and interoperability remain available in self-hosted operation without remote entitlement checks.
- Shared coordination uses reach-back to Scribe's versioned HTTP API; authorized agents use a first-class bounded MCP server over the same application services.
- Local products retain local authority and operation during Scribe outages; Scribe never requires direct access to their repositories or databases.

## Open Questions

None at the epic boundary. Child nodes retain implementation-specific questions; the lab-envelope node defines measured review triggers.
