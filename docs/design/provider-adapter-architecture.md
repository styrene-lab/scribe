+++
id = "56333c93-ec63-45c1-82ee-efda08881e59"
kind = "design_node"
title = "Forge Provider Adapter Architecture"
tags = ["design", "providers", "github", "forgejo"]

[data]
title = "Forge Provider Adapter Architecture"
status = "resolved"
issue_type = "design"
priority = 2
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["ffc9b33a-5402-46ad-9525-a7a8ee1e0bff", "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e"]
open_questions = []
+++

## Overview

# Forge Provider Adapter Architecture

Refactor the current GitHub and Forgejo issue clients into provider adapters that can support the workbench without leaking provider DTOs into the domain.

## Scope

- Provider capabilities and discovery.
- Repository, issue, pull request, review, check/build, release, label, milestone, team, and webhook APIs.
- Provider-native lifecycle and revision preservation.
- GitHub App installation support and Forgejo OAuth/service identity.
- Cursor pagination, conditional requests, rate limits, retries, and backoff.
- Webhook signature verification, replay protection, deduplication, and reconciliation.
- Deterministic normalization into `styrene-work` observations.
- Source-specific mutation handlers with typed conflicts.
- Contract tests and recorded fixtures shared across adapters.

Retain sound HTTP, pagination, HTTPS, and credential protections from current clients; rewrite the narrow `ForgeIssue`-centric abstraction where it blocks richer provider capabilities.

## Adversarial Review Findings

- **Finding 1:** The proposed surface is too broad for one refactor; issue, PR/review, and check/release capabilities need staged adapter contracts.
- **Finding 2:** Webhooks are hints, not truth; every adapter requires periodic authoritative reconciliation and deletion/tombstone discovery.
- **Finding 3:** Provider permission drift, installation suspension, repository transfer, and API version drift were omitted.
- **Finding 4:** Recorded fixtures can contain private source content and credentials and require sanitization and access policy.

## Initial adapter contract

The first stable provider contract is defined by required behavior, not by assuming exactly two providers. Forgejo is the only v0.1 implementation and acceptance target. GitHub follows after Hub dogfood and must implement the same issue-observation conformance suite before becoming supported. Additional providers may implement the contract later without widening the core merely to accommodate hypothetical APIs.

### Staged object coverage

v0.1 normalizes only:

- installation and repository descriptors/capabilities,
- issue metadata required by the Gate 1 projection,
- labels, author, assignees, native lifecycle, revision evidence, URLs, source health, and tombstones,
- webhook hints plus authoritative paginated reconciliation.

Pull requests, reviews, checks/builds, releases, deployments, milestones, teams, comments, reactions, attachments, and code remain native deep links or absent until a vertical slice names them. Mutation is outside this read adapter and enters only through the later capability-specific command contract.

### Capability discovery and versioning

- Each installation records provider kind/version, adapter implementation version, discovery time, authentication mode, API base, and installation-wide capability set.
- Each repository binding records a capability override/effective set because permissions and features vary by repository.
- Capability IDs are namespaced, versioned semantic identifiers such as `forge.issue.observe@1`; unknown capabilities are ignored but preserved in diagnostics.
- Discovery reruns on credential rotation, provider version change, repository binding change, explicit admin refresh, and permission-denied responses. Capability loss is effective immediately for new operations and emits source health/audit evidence.
- A cached capability never substitutes for a live provider permission check before later mutations.

### Fixture policy

Recorded provider traffic is private raw material and is never committed directly. A deterministic sanitizer:

- removes authorization, cookies, signatures, tokens, emails, bodies, comments, and unknown headers;
- replaces hostnames, owner/repository names, usernames, numeric IDs, URLs, and timestamps with stable synthetic values while preserving referential relationships and pagination/revision shape;
- rejects unrecognized fields by default rather than copying them through;
- emits a provenance manifest naming provider version, sanitizer version, scenario, and source digest without source content.

A fixture enters the repository only after automated secret scanning, schema allowlist validation, and human diff review. Private raw captures are encrypted, access-restricted, and deleted within seven days after fixture approval. Hand-authored minimal fixtures are preferred where they prove the same contract.

### Rename, transfer, deletion, and actor identity

- Repository identity uses the provider's immutable repository ID under concrete installation authority. Rename and transfer update locator/owner metadata without changing Scribe source or work IDs.
- If a provider cannot prove stable identity across transfer, the adapter emits an old-source tombstone plus a new source and an explicit possible-supersession diagnostic; it never guesses equivalence.
- Confirmed repository deletion emits source tombstones after authoritative reconciliation. Permission loss or temporary 404/403 marks the source unavailable and retains last-known-good state.
- User identity uses immutable provider subject ID. Rename changes aliases/display only; deleted users become tombstoned actor references retaining opaque subject and historical attribution, not reassigned identities.

### Protocol choice

Forgejo uses REST in v0.1. GitHub also begins with REST because the issue slice, conditional requests, pagination, rate-limit headers, and recorded fixtures are sufficient. GraphQL is justified only by a measured endpoint-count/rate-limit problem or a later cross-object projection that REST cannot fetch within the operating envelope; it must remain behind the same adapter behavior and gain independent query-cost, pagination, error, and fixture tests.

## Runtime behavior

- Adapter calls have explicit connect/request/overall timeouts, bounded pages/items, cancellation, and normalized retry classification.
- `429` and provider rate-limit exhaustion persist reset time and schedule one wake-up with jitter; workers do not poll or exponentially retry before the known reset.
- Retryable transport and `5xx` failures use capped exponential backoff with jitter and a maximum attempt/age budget. Authentication, permission, schema, and deterministic normalization failures do not retry blindly.
- Webhook deliveries are verified and deduplicated before becoming reconciliation hints. They can advance one object quickly but cannot certify deletion or complete source state.
- Normalization is deterministic over sanitized fixtures; adapter DTOs and provider error bodies never escape the adapter crate.

## Resolved decisions

- GitHub issues are the initial deployment-backed adapter target. Forgejo conforms to the same behavior contract and becomes an enabled target when a Forgejo installation exists.
- The stable contract is provider-open and behavior-specific rather than an enum closed to Forgejo/GitHub.
- Non-issue provider objects remain deep links/deferrals until a named vertical slice requires them.
- Capabilities are versioned at installation and repository scope and are never treated as live mutation authorization.
- Recorded fixtures are allowlist-sanitized, secret-scanned, human-reviewed, and raw captures expire within seven days.
- Immutable provider IDs survive rename/transfer; ambiguous transfer never causes guessed identity; permission loss is not deletion.
- REST is the default for Forgejo and initial GitHub support; GraphQL requires measured justification.
- Webhooks accelerate observation but periodic reconciliation remains authoritative.

## Open Questions

None for the initial adapter contract. Reopen when a post-dogfood provider/object slice demonstrates a missing behavior.
