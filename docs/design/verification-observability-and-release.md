+++
id = "ee74a4f1-776a-4d31-94ae-c4723d57d5c1"
kind = "design_node"
title = "Verification, Observability, and Release Governance"
tags = ["design", "testing", "observability", "release"]

[data]
title = "Verification, Observability, and Release Governance"
status = "resolved"
issue_type = "design"
priority = 2
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["ffc9b33a-5402-46ad-9525-a7a8ee1e0bff", "d608e746-2624-4f32-ae1a-a35e212bca84", "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e", "04709955-b2e6-44b8-9259-be26d692bf91"]
open_questions = []
+++

## Overview

# Verification, Observability, and Release Governance

Define how the workbench is proven correct and operated safely as it replaces the current architecture.

## Test layers

- Domain invariants and authorization tests.
- `styrene-work` schema/fixture and adapter conformance tests.
- Provider contract tests with recorded fixtures and live opt-in smoke tests.
- PostgreSQL migration, backup, removable-media import/restore, crash-recovery, lock, and concurrency tests.
- Webhook replay/deduplication and job idempotency tests.
- Command conflict and indeterminate-outcome tests.
- API contract, compatibility, and security tests.
- UI component, accessibility, responsive, and end-to-end tests.
- Hub deployment smoke and rollback tests.

## Operational evidence

Define SLOs for API availability, webhook lag, source freshness, job completion, and command reconciliation. Expose generation IDs, source warnings, rate-limit state, queue depth, and correlation IDs. Establish staged releases, migration gates, dogfood acceptance criteria, and explicit rollback conditions.

## Adversarial Review Findings

- **Finding 1:** The test list lacked property tests for normalization, authorization isolation tests, provider contract drift detection, and chaos/fault injection.
- **Finding 2:** SLOs require measurement windows, error budgets, and ownership; naming metrics alone is insufficient.
- **Finding 3:** Observability must avoid leaking source content, secrets, webhook payloads, or private repository names.
- **Finding 4:** Release governance needs compatibility matrices spanning Scribe, styrene-work, Forgejo, Signum, Hub manifests, and clients.

## Verification and release decision

### Release-blocking invariants

A release cannot promote when any applicable item fails:

- workspace/authorization isolation, session/grant revocation, secret/content redaction, and path/SSRF/webhook security tests;
- `styrene-work`, HTTP, MCP, persistence, and provider-adapter contract fixtures for the supported compatibility matrix;
- idempotent reconciliation, tombstone/access-loss behavior, projection determinism, snapshot watermark consistency, and restart/crash recovery;
- migration preflight, verified backup, clean restore, and declared rollback path;
- first-slice E2E acceptance including Forgejo outage/staleness and HTTP↔MCP conformance;
- no unresolved Critical/High vulnerability in shipped code/image unless a time-bounded written exception names owner, exposure, compensating control, and removal release;
- load qualification at the documented 20-person/50-repository/100,000-observation/25,000-current-row envelope;
- mutation-specific conflict, permission, expected-revision, idempotency, timeout/indeterminate, reconciliation, and audit tests before Gate 7 can enable mutation.

Latency, freshness, backup/RTO, queue age, and resource objectives are release-blocking when a controlled qualification run repeatedly exceeds their threshold or regresses by more than 20% from the last promoted release without explanation. Single noisy samples and dashboard availability are diagnostic. Trace sampling rate, cache hit rate, PostgreSQL bloat below alert threshold, and provider headroom are diagnostic until they cause a defined objective or safety invariant to fail.

### Test lanes and live providers

- Pull requests run unit/property, sanitized provider fixture, schema/conformance, migration-fixture, authorization, API/MCP, UI component/accessibility, and deterministic fault-injection tests without network access.
- Main/nightly runs container, PostgreSQL crash/restart, backup/restore, load, browser E2E, and controlled provider smoke tests.
- Live Forgejo smoke uses a dedicated disposable Hub/staging organization, least-privilege credential, synthetic repositories/issues, fixed cleanup prefix, request budget, and hard timeout. It never targets operator repositories or runs from untrusted fork CI.
- GitHub live smoke begins only when GitHub support enters scope and uses an equivalent dedicated installation/repository. Missing live-provider credentials skip only the smoke lane, never fixture/conformance tests; release promotion requires a recent successful smoke for each enabled provider.

### Baseline load and faults

Qualification uses the operating-envelope dataset with ten browser sessions, sustained 10 webhook events/second for ten minutes, 50-event/second short bursts, concurrent full reconciliation, HTTP queries, and bounded MCP reads. It injects:

- provider timeout, `429` with long reset, `401/403`, malformed payload, pagination repetition, and schema drift;
- duplicate/out-of-order webhooks, process kill during inbox/job/projection work, expired lease, and poison normalization;
- PostgreSQL restart, connection exhaustion, lock contention, disk-low preflight, and migration interruption before/after transactional boundary;
- Scribe restart and network partition during API/MCP reads, SSE overflow/gap, authorization revocation, and command indeterminate outcome;
- missing/corrupt/partial backup media, wrong key/checksum, unsupported schema, and clean restore.

Pass criteria are the documented SLOs plus invariant preservation: no lost acknowledged intake, no unauthorized data, no false-current source, bounded recovery, and no duplicate remote effect.

### Provider fixtures

The provider-adapter sanitization contract is mandatory: allowlisted fields, deterministic synthetic identity replacement, unknown-field rejection, secret scanning, human review, provenance manifest, and deletion of encrypted raw captures within seven days. Fixtures are reviewed at provider-version change or at least every 90 days while the adapter is enabled; a live-smoke/schema diff opens an explicit rotation task rather than silently regenerating golden files.

### Migration and rollback evidence

A migration is **binary reversible** only when automated tests prove old and new application binaries both operate on the post-migration schema and the migration declares no destructive semantic loss. A down SQL file alone is not evidence.

A release with a one-way migration is rollback-safe only when:

1. preflight and compatibility matrix identify it as one-way;
2. a pre-migration encrypted removable-media bundle is verified;
3. the new version restores the bundle into a clean database and passes integrity/E2E checks;
4. the old version is deployed against a clean restore of that pre-migration bundle and passes its smoke suite;
5. measured restore plus deployment fits the current RTO;
6. operator runbook, maintenance window, and abort points are reviewed.

### Ownership and incidents

- The Scribe maintainer/on-call owns release decisions, application incidents, migrations, and coordination until explicitly handed off.
- The adapter owner for each enabled provider owns contract breakage and fixture/live-smoke repair; the Scribe incident lead owns user communication and rollback/degradation decisions.
- Hub operations owns node, Gateway, PostgreSQL service, backup-media attachment, and ArgoCD substrate incidents, with Scribe providing application diagnostics/runbooks.
- During dogfood there is no 24/7 promise. High-severity security/data-isolation or possible data-loss incidents disable affected ingress/mutation, preserve evidence without content leakage, and require explicit maintainer re-enable after review.

## Resolved decisions

- Safety, isolation, contract, migration/recovery, first-slice E2E, and qualified-envelope invariants block release.
- Objective regressions block only when reproduced or greater than 20% without accepted explanation; purely advisory telemetry remains diagnostic.
- PR tests are offline/deterministic; controlled nightly/release lanes use disposable least-privilege live-provider fixtures.
- The documented envelope and fault matrix define initial Hub qualification.
- Provider fixture sanitization/rotation follows one shared adapter contract and raw captures expire in seven days.
- Rollback safety is demonstrated with binary compatibility or timed clean restore—not inferred from a down migration or image rollback.
- Scribe maintainers own incident/release coordination; provider adapter and Hub substrate owners have explicit component responsibility.

## Open Questions

None for initial release governance. Reopen when the team establishes a formal on-call/SLA or adds another enabled provider.
