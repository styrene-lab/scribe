+++
id = "0d729b36-b159-4d6d-95a9-17ec461b94f2"
kind = "design_node"
title = "Program Sequencing and First Vertical Slice"
tags = ["design", "roadmap", "delivery", "vertical-slice"]

[data]
title = "Program Sequencing and First Vertical Slice"
status = "resolved"
issue_type = "design"
priority = 0
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["558e2f46-63d5-4b59-9b00-9090c2325ec4", "38a451a8-34b3-4891-a277-4f6b1ab735ac", "ffc9b33a-5402-46ad-9525-a7a8ee1e0bff", "80baa185-9b1d-4886-9eb8-0aa9c5a65b02"]
open_questions = []
+++

## Overview

# Program Sequencing and First Vertical Slice

Convert the design program into an evidence-driven delivery sequence with explicit gates, dependencies, compatibility windows, and rollback points.

## Required plan

- Define the first dogfood workflow and measurable success criteria.
- Inventory current consumers and decide whether migration or clean break is justified.
- Separate upstream `styrene-work` changes from Scribe-local implementation.
- Deliver one read-only end-to-end slice before introducing remote mutation.
- Establish milestones for domain/storage, provider observation, API, UI, commands, Hub deployment, and integration clients.
- Define exit criteria and explicit deferred scope for every milestone.
- Track cross-repository changes and compatibility matrices.

## Adversarial Review Findings

- **Finding 1:** The original program had no critical path; all architecture nodes could progress independently and create incompatible assumptions.
- **Finding 2:** Attempting provider breadth, team domain, realtime API, UI, mutation, and Hub deployment concurrently would maximize rework.
- **Finding 3:** Perpetual bidirectional synchronization between writable systems is not a product goal. External coordination systems should be imported and cut over; enduring provider authorities are observed and commanded explicitly.
- **Finding 4:** A read-only vertical slice is necessary but insufficient as the final milestone; one guarded mutation must eventually prove authority routing.

## Delivery decision

The first vertical slice is **GitHub-first by deployment evidence, read-only, single-workspace, and issue-focused**, deployed as one Scribe service with an embedded browser UI and PostgreSQL state on Styrene Hub. The provider boundary remains shared with Forgejo, which becomes an enabled deployment target only after an actual Forgejo installation exists.

It proves this complete path:

```text
Forgejo installation + selected repositories
  → authenticated reconciliation
  → immutable styrene-work observations
  → workspace-scoped current projection
  → Scribe HTTP query API + bounded read-only MCP resources/tools
  → Workbench Attention + Engagement detail
  → Omegon reach-back context + native Forgejo deep link
```

This slice deliberately does **not** copy issues into Scribe-owned tasks, write Flynt files, mutate Forgejo, mirror Git repositories, or ingest GitHub.

### Dogfood fixture

Use the Styrene Forge workspace itself:

- Workspace: `styrene-lab`
- Initial engagement: **Scribe Workbench MVP**
- Repositories: `scribe`, `styrene-work`, and `styrene-hub`
- Primary persona: maintainer coordinating a cross-repository delivery
- Primary job: identify the engagement’s current issues, blocked/stale work, source freshness, and native location without visiting each repository separately

The fixture must include seeded provider issues, and the live smoke path uses GitHub when suitable repository issues exist. Acceptance cannot depend on an empty-state demo or on an undeployed Forgejo instance.

### Slice acceptance criteria

1. A workspace administrator can configure one GitHub installation and bind the three repositories without storing a raw token in application tables.
2. Reconciliation is idempotent, paginated, bounded by timeout, and records per-source success, failure, cursor/watermark, observed time, and rate-limit state.
3. Provider issues retain native ID, URL, state, author/assignee identity, labels, revision evidence, and repository authority in `styrene-work` observations.
4. Restarting Scribe rebuilds or restores the same current projection without duplicating observations.
5. The API returns a workspace-scoped engagement view and stable paginated work query with explicit source freshness and warnings.
6. The Workbench shows Attention and Engagement detail, including why each item is highlighted, and links to GitHub for native operations.
7. With a read-only delegated grant, Omegon can reach back through Scribe's MCP server to list the engagement, retrieve bounded work context, explain freshness/attention, and obtain canonical Scribe/provider links without receiving issue bodies or unrestricted workspace dumps.
8. The HTTP and MCP representations pass conformance fixtures for identity, freshness, redaction, pagination, and authorization; both invoke the same application policy boundary.
9. A provider outage preserves last-known-good data, marks it stale in HTTP and MCP, and does not present an empty workspace as current truth.
10. Revoking repository or MCP-grant access removes data from subsequent authorized projections and searchable/tool output within a measured bound.
11. Backup and restore reproduce the workspace, installation metadata, engagement bindings, observations, and projection on the Hub deployment.
12. Logs and metrics expose correlation IDs and health without leaking issue bodies, repository credentials, webhook payloads, private titles, MCP arguments, or tool results.

### First mutation proof

Mutation is a separate gate after the read-only slice. The first command will be **Forgejo issue state transition** with:

- human actor and workspace authorization,
- current provider permission check,
- expected revision,
- idempotency key and mutation fingerprint,
- persisted pending/indeterminate state,
- read-after-write reconciliation,
- audit correlation from UI command to resulting observation.

No bulk, cross-authority, assignment, relation, comment, or mirroring mutation ships in this gate.

### Explicit v0.1 exclusions

- Additional forge providers beyond the deployment-backed GitHub slice and the existing deployment-gated Forgejo adapter
- Pull requests, reviews, checks, releases, and deployments
- Perpetual bidirectional issue synchronization and Git repository mirroring
- Markplane mutation from Scribe; the first Markplane integration is a read-only repository source
- Flynt task materialization
- Omegon execution ingestion or agent-initiated mutation; v0.1 MCP is read-only reach-back context
- Notifications and external delivery channels
- Custom workflows, arbitrary fields, configurable ranking formulas, and portfolio planning
- multiple PostgreSQL primaries, read replicas, high availability, hosted multi-tenancy, billing, SCIM, SAML matrices, regional replication, and compliance bundles
- Provider comments, attachments, reactions, and code search

### Milestone gates

| Gate | Deliverable | Exit evidence |
|---|---|---|
| 0 | Legacy disposition and product boundary | No unidentified consumer blocks a clean break; obsolete Codex path leaves default build. |
| 1 | Minimal upstream contracts | Concrete authority/installation identity, workspace scope, actor refs, tombstones, revision and source freshness fixtures in `styrene-work`. |
| 2 | Domain and PostgreSQL | Workspace, installation, binding, engagement, observation, cursor, and projection migrations with isolation/restart tests. |
| 3 | Provider observation | A GitHub-backed seeded fixture reconciles idempotently through the shared provider contract; stale/outage/access-revocation cases pass without requiring a Forgejo deployment. |
| 4 | Read API, MCP, and projection | Stable HTTP query/cursor behavior, deterministic attention reasons, bounded MCP resources/tools, delegation, and HTTP↔MCP conformance pass contract tests. |
| 5 | Browser slice | Primary workflow passes responsive/accessibility E2E tests against realistic seeded data. |
| 6 | Hub dogfood | Backup/restore, restart, upgrade, metrics, and degraded-source drill pass on Brutus. |
| 7 | Guarded mutation | One issue-state command passes conflict, timeout, replay, permission, and reconciliation tests. |

GitHub observation is the initial deployment-backed adapter because the Styrene repositories currently live there. Forgejo remains supported by the same adapter contract but does not gate dogfood until an installation exists. Markplane becomes the next source adapter after Hub dogfood because it proves cross-authority composition rather than merely adding another forge. Permanent bidirectional synchronization is outside the product strategy; bounded migration importers or one-way downstream bridges are added only for evidenced engagements.

### Gate prerequisites now fixed

- **Legacy data:** no discovered deployment data must survive. The first incompatible release is a clean break; a bounded offline importer is created only when an operator presents non-empty legacy state.
- **Upstream contract:** Gate 1 blocks on concrete authority/installation identity, workspace-scoped snapshots, immutable provider actor references, tombstones, provenance/revision, source freshness, and serialization fixtures in `styrene-work`. Generic mutation envelopes, mirror/equivalence, realtime resume, PR/review/check/release core models, and cross-provider person merging follow later.
- **Mutation authorization:** Gate 7 is the only release gate that may enable provider mutation. It requires Gates 0–6 complete plus passing permission, expected-revision conflict, idempotency/replay, timeout/indeterminate-outcome, read-after-write reconciliation, and audit-correlation tests. Mutation is disabled by default until an administrator explicitly enables that capability for the installation.

### Post-dogfood order

1. Add a read-only Markplane source for the default branch of bound repositories.
2. Show Markplane tasks/epics and provider issues together without merging authority.
3. Add explicit Scribe-owned relations between those objects and engagements.
4. Prove one guarded Forgejo issue-state mutation.
5. Enable live Forgejo observation when a Forgejo installation exists and its adapter passes the shared provider conformance suite.
6. Add a bounded migration importer or optional one-way downstream bridge only when an active engagement supplies concrete source data, destination needs, and an owner outside Scribe core.

No item in this order implies hosted SaaS, multi-tenant billing, enterprise identity, or distributed workers.

## Resolved decisions

- GitHub-first and read-only is the initial deployed slice; Forgejo remains a supported provider target but is deployment-gated.
- The first UI workflow is Attention → Engagement → native issue; the corresponding agent workflow is read-only MCP reach-back to the same engagement projection.
- `scribe`, `styrene-work`, and `styrene-hub` form the initial cross-repo fixture.
- The service is a modular monolith with one small PostgreSQL primary on Hub.
- Provider mutation is separately gated and begins with one issue-state transition.
- Additional forge breadth is not a v0.1 requirement; perpetual bidirectional synchronization is not a product goal.
- Gate 1's bounded `styrene-work` schema is the only upstream blocker for the read-only slice; broader work and mutation contracts follow evidence.
- Provider mutation remains disabled until Gate 7 passes and an administrator explicitly enables the installation capability.
- The clean break is authorized against audited state; any later-discovered non-empty legacy database uses an offline one-way importer rather than a compatibility runtime.

## Open Questions

None. Gate prerequisites are fixed above; reopen only when acceptance evidence invalidates one.

