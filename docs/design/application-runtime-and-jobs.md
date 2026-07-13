+++
id = "04709955-b2e6-44b8-9259-be26d692bf91"
kind = "design_node"
title = "Application Runtime, Events, and Background Jobs"
tags = ["design", "runtime", "events", "jobs"]

[data]
title = "Application Runtime, Events, and Background Jobs"
status = "resolved"
issue_type = "design"
priority = 2
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["a71d4303-ee03-418e-aa6f-7a39117a6c36", "56333c93-ec63-45c1-82ee-efda08881e59", "ffc9b33a-5402-46ad-9525-a7a8ee1e0bff"]
open_questions = []
+++

## Overview

# Application Runtime, Events, and Background Jobs

Design the long-running Scribe backing service around immutable work projections and durable integration processing.

## Scope

- Application service boundary and startup lifecycle.
- Concurrent source refresh with per-source timeout and cancellation.
- Webhook inbox, deduplication, transactional outbox, scheduled reconciliation, and retry/dead-letter handling.
- Publication of immutable generation-numbered team snapshots and incremental change events.
- Durable job leases so a later multi-worker deployment does not duplicate work.
- Graceful shutdown, crash recovery, maintenance mode, and schema migration coordination.
- Health, readiness, source freshness, and degraded-mode semantics.
- In-process scheduler backed by PostgreSQL durable jobs; separable workers or an external queue only when measured need justifies them.

The current request-driven extension runtime should become one client/adapter of the service rather than the sole process model.

## Adversarial Review Findings

- **Finding 1:** Inbox, outbox, scheduler, and snapshot publication need a transaction boundary; listing them is not a design.
- **Finding 2:** Exactly-once execution is unattainable across remote providers; semantics must be at-least-once with idempotent effects and reconciliation.
- **Finding 3:** A single generation over independently stale sources can imply false consistency; per-source observation watermarks must remain visible.
- **Finding 4:** Dead-letter queues need operator remediation and privacy controls, not indefinite payload retention.

## Runtime decision

One Scribe process hosts HTTP/MCP handling, webhook intake, the scheduler, workers, and projection publication in v0.x. This is a validated operating-envelope decision, not a safety guarantee: all durable coordination lives in PostgreSQL, work classes have independent concurrency budgets, provider I/O is bounded, and process saturation/readiness metrics trigger review. Restarting the process loses no accepted webhook, leased job, command intent, or published generation.

### Transactional intake and effects

- Webhook receipt verifies signature and body limits, then commits inbox identity, bounded normalized/raw-retention metadata, and an enqueue intent in one transaction before acknowledging success.
- Application/domain changes and corresponding outbox records commit in the same transaction. Dispatch marks delivery separately; consumers deduplicate by stable event ID.
- Remote provider calls never occur inside PostgreSQL transactions. Commands persist intent before I/O and resolve success/conflict/indeterminate only through provider evidence and reconciliation.
- Jobs are at-least-once. Handlers must make local effects idempotent through natural uniqueness, operation keys, or compare-and-set revision checks.

### Ordering and concurrency

The runtime promises no global order.

- Inbox delivery is deduplicated by `(installation_id, provider_delivery_id)` and retains provider occurrence time only as evidence, not sequence authority.
- Repository reconciliation is serialized by repository-source key. Multiple repositories and independent installations may reconcile concurrently within provider and global budgets.
- Work-item projection updates serialize through PostgreSQL row/revision checks. Older observations remain evidence but cannot replace a current projection whose provider revision/observation ordering dominates them.
- Engagement projection publication serializes by workspace and generation; unrelated workspace-independent maintenance may run concurrently.
- Commands serialize by authority plus native target ID and use expected revision/idempotency. A later duplicate returns the recorded outcome rather than invoking the provider again.
- Backup, schema migration, destructive purge, and projection rebuild are mutually exclusive maintenance classes. Migration and restore also require application maintenance mode.

The initial worker budgets are configuration with safe upper bounds: API admission is independent; webhook normalization, provider refresh, projection, outbox dispatch, and maintenance each use separate semaphores. Defaults are qualified in the Hub load profile rather than inferred from CPU count.

### Durable leases and recovery

- A job row records kind, scope key, payload/schema version, attempt, `not_before`, lease owner/expiry, idempotency key, correlation ID, and last classified error.
- Workers claim ready jobs with `FOR UPDATE SKIP LOCKED`. Lease renewal is bounded and stops on cancellation or shutdown.
- A reclaimed expired lease increments recovery evidence; handler idempotency—not the lease—prevents duplicate effects.
- Graceful shutdown stops intake, stops claiming jobs, cancels bounded read-only work, and lets effectful handlers checkpoint before the termination deadline. Remaining leases expire for recovery.

### Poison quarantine and replay

- Deterministic schema, authorization, normalization, invariant, or unsupported-version failures bypass blind retry and enter quarantine after the first classified confirmation.
- Transient failures enter quarantine after the class-specific attempt or age budget. Quarantine stores the minimal redacted payload reference, error class/digest, code/adapter version, attempts, source/correlation IDs, and timestamps; raw provider bodies follow the seven-day retention ceiling.
- Quarantined work is excluded from normal claiming and raises source-health/operator attention without blocking unrelated keys.
- Replay requires an Administrator to choose a specific item or bounded class after deploying a fix. Replay creates a new job generation linked to the quarantine record and original idempotency key; it never edits or silently resets history.
- Dry-run re-normalization is available before replay. Successful reconciliation may supersede the need to replay but records that disposition explicitly.

### Snapshot atomicity

A Scribe snapshot is atomic only for Scribe's materialized projection transaction, not a claim that providers were observed simultaneously.

- Each source refresh produces a source watermark containing source ID, provider cursor/revision evidence, observed-at time, success/error, and refresh-run ID.
- A workspace generation transaction applies a bounded set of observation/projection changes and records the exact source watermark vector used.
- Readers receive one committed generation plus its per-source watermark vector. They never receive a mixture of projection rows from two generations.
- A source that did not refresh remains represented by its last-known watermark and stale/error state. No global `fresh=true` exists unless every required source independently satisfies the freshness policy.
- Large rebuilds stage rows under a candidate generation and atomically switch the workspace generation pointer after invariant checks.

### Rate-limit representation

- Provider/installation state records limit kind, remaining/limit where known, authoritative reset/retry time, observation time, and scope.
- A rate-limited job moves to `waiting_rate_limit` with `not_before = reset + bounded_jitter`; one coalesced wake-up exists per installation/rate bucket.
- No worker repeatedly polls before `not_before`. New work for the same bucket coalesces behind that wake-up while unrelated providers continue.
- Secondary/abuse limits without a reliable reset use capped backoff and a circuit-open interval. UI/API/MCP expose degraded freshness and known reset time without treating the source as empty.

### Operational limits and split trigger

The one-process topology remains valid while the qualified envelope meets API latency, reconciliation freshness, queue age, lease recovery, and memory objectives. Repeated saturation across three operating windows, inability to isolate effectful work from API latency, or a need for jobs to survive application maintenance starts a design review for separate workers. It does not automatically prescribe a new queue backend; PostgreSQL leases remain sufficient until measurements disprove them.

## Resolved decisions

- One process hosts API/MCP, scheduler, ingestion, workers, and projections in v0.x; PostgreSQL contains every accepted durable handoff.
- Semaphores and keyed serialization isolate work classes; there is no global ordering guarantee.
- Reconciliation serializes per repository source, commands per authority/native target, and projection publication per workspace generation.
- Jobs are at-least-once with durable leases and idempotent handlers.
- Poison work is quarantined with bounded evidence and requires explicit dry-run/replay or reconciliation disposition.
- Snapshot atomicity means one committed Scribe generation plus an exact per-source watermark vector, not simultaneous provider truth.
- Rate-limit waits are persisted and coalesced without polling storms.
- Separate workers are triggered by measured objective failure, not anticipated scale.

## Open Questions

None for the v0.x runtime. Reopen when qualification evidence violates the stated one-process or PostgreSQL-lease bounds.
