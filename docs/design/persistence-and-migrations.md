+++
id = "a71d4303-ee03-418e-aa6f-7a39117a6c36"
kind = "design_node"
title = "Persistence, Indexing, and Migration Architecture"
tags = ["design", "storage", "sqlite", "migration"]

[data]
title = "Persistence, Indexing, and Migration Architecture"
status = "seed"
issue_type = "design"
priority = 2
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["d608e746-2624-4f32-ae1a-a35e212bca84", "ffc9b33a-5402-46ad-9525-a7a8ee1e0bff", "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e"]
open_questions = [
  "Should selected public issue titles be permitted as metric labels, or should all content-derived labels remain prohibited?",
]
+++

## Overview

# Persistence, Indexing, and Migration Architecture

Turn the current sync SQLite database into an intentional application persistence layer for a modular monolith.

## Scope

- Separate authoritative Scribe domain state, provider observations/cache, sync cursors, event inbox/outbox, jobs, and derived read models.
- Preserve SQLite as the first-class single-team deployment backend with WAL, bounded transactions, backup/restore, integrity checks, and versioned migrations.
- Define repository interfaces that permit a later PostgreSQL implementation without reducing SQLite to a second-class test mode.
- Define retention and compaction for provider payloads, events, audit records, and snapshots.
- Plan migration from current `issue_task_map`, `work_log`, and configuration files.
- Treat secrets as references to a secret substrate, never database plaintext.
- Define data export, workspace deletion, recovery, and schema rollback policy.

A database rewrite is justified where current tables encode issue↔task-file synchronization rather than the new application domain.

## Adversarial Review Findings

- **Finding 1:** A generic repository abstraction can conceal transaction and concurrency differences; behavior-level storage contracts are safer than pretending SQL backends are identical.
- **Finding 2:** The node lacked encryption-at-rest posture, attachment/blob handling, full-text search strategy, and database size limits.
- **Finding 3:** Event inbox/outbox, normalized observations, current projections, and audit history need explicit uniqueness and retention invariants.
- **Finding 4:** Migration from config files needs provenance and collision policy, not only dry-run and backup.

## Gate 2 persistence decision

SQLite is the only v0.x application backend. It is opened by one Scribe process on a ReadWriteOnce local Hub volume with WAL, foreign keys, busy timeout, bounded transactions, and application-controlled migrations. PostgreSQL is not implemented, tested, or represented by fake portable SQL in v0.x.

### Persistence boundaries

Use behavior-specific repositories and transaction services rather than a generic CRUD/storage abstraction. Domain APIs accept opaque IDs and domain records; no `rusqlite` row, connection, SQL fragment, or SQLite error escapes the store crate. A later PostgreSQL implementation must satisfy domain behavior tests but may use different SQL, locking, migrations, and batching.

### Schema families

Every workspace-owned table begins with or contains a non-null `workspace_id`, and every uniqueness/index rule includes it unless the row is intentionally process-global.

1. **Domain:** workspaces, memberships, provider installations, repository bindings, engagements, engagement repositories, annotations/revisions, saved views.
2. **Identity/session:** identity links, hashed sessions, authorization generation, bootstrap completion.
3. **Source evidence:** source descriptors, refresh runs/watermarks, retained normalized observations, tombstones, minimal encrypted/raw diagnostic payload references when explicitly retained.
4. **Coordination:** engagement-work relations and later cross-authority relations.
5. **Runtime:** webhook inbox, durable jobs, idempotency/mutation records, transactional outbox.
6. **Derived:** current work projection, attention reasons, search index, activity projection.
7. **Audit:** append-only hash-chained events and export checkpoints.

SQLite foreign keys prevent cross-workspace parent/child references through composite keys where practical. Repository methods also require a `WorkspaceId` parameter; an unscoped `list_all` API is not exposed to request handlers.

### Provider payload retention

- Canonical retained evidence is normalized observation plus provenance, revision/digest, source cursor, and selected typed facet.
- Raw webhook bodies are retained only in the inbox until signature verification, normalization, and successful projection, then deleted within 24 hours.
- Failed/poison payloads retain a redacted or encrypted bounded body for at most 7 days with administrator-only access; secrets and authorization headers are never persisted.
- Full provider issue bodies are retained only when required for an authorized detail view and are excluded from v0.1 search. Comments and attachments are not ingested.
- Last-known-good observations remain while the repository binding exists and through the archived-engagement retention window; removing a binding starts an explicit purge/tombstone workflow.

### SQLite operating settings

- `PRAGMA foreign_keys = ON`
- WAL journal mode
- `synchronous = FULL` for domain, audit, command, and migration transactions; performance changes require fault-test evidence
- bounded busy timeout and transaction duration metrics
- one connection pool owned by the process with write serialization at the store service
- regular `quick_check`; scheduled full integrity check during maintenance
- checkpoint monitoring and explicit checkpoint before migration backup

### Migration policy

- Monotonic numbered migrations with schema version recorded in SQLite.
- Application startup refuses to run against a newer schema.
- Preflight checks free space, integrity, current version, and backup presence before migration.
- Every migration that changes authoritative data has fixture tests from the previous released schema.
- Destructive removal follows expand/migrate/contract across application releases when rollback compatibility is required.
- A migration declares its minimum compatible application version and whether application rollback is safe.
- ArgoCD rollback is blocked when the target binary is not schema-compatible.
- One-way migrations require a verified pre-migration backup and a restore-based rollback procedure; down migrations are not fabricated when data loss would make them dishonest.

### Backup and recovery

- Use SQLite online backup API or `VACUUM INTO` from the application/maintenance command; never copy a live database file without coordinating WAL.
- Backup contains database, schema/application version, config excluding secrets, required blob/fixture manifests, checksum, and encryption metadata.
- Encrypt backups with a Hub secret-substrate key and verify checksum before declaring success.
- Scheduled daily backup gives RPO ≤ 24 hours; migration/upgrade requires an immediate preflight backup.
- Quarterly restore drill into a clean Scribe deployment must meet the 30-minute RTO and validate workspace, memberships, installations without secret values, engagements, observations, relations, audit chain, and projection rebuild.

### Search and blobs

Use SQLite FTS5 for the bounded normalized metadata index. Search rows carry workspace and repository binding identity and are deleted in the same transaction as access revocation projection changes. Attachments/object blobs are absent from v0.1; introducing them requires a separate storage design rather than BLOB columns by default.

### Legacy disposition

The audited legacy `sync.db` is empty. New migrations start a new application schema/database and never reinterpret `issue_task_map` or `work_log` as new-domain tables. Preserve a schema-v3 fixture for detection. If a non-empty external installation appears before removal, provide an offline one-way export/import command into engagement annotations/external references where meaning is preservable; do not dual-write old and new schemas.

### Size and review limits

At the tested envelope, target 100,000 retained observations and 25,000 current rows. Emit warnings as database size, WAL checkpoint duration, backup duration, or lock wait approaches service objectives. No hard arbitrary database-size limit is enforced before evidence identifies one.

## Resolved decisions

- SQLite is the sole v0.x backend; PostgreSQL is a future implementation, not a compatibility constraint.
- Workspace scoping is structural in keys, repository APIs, and search indexes.
- Normalized observations are retained evidence; raw payload retention is bounded and minimized.
- FTS5 indexes normalized metadata only in v0.1.
- Backups use SQLite-aware online mechanisms, encryption, checksums, and quarterly restore drills.
- Migration rollback is compatibility- or restore-based; dishonest down migrations are forbidden.
- Legacy schema is detected but not opened as the new application schema.
- Attachments and blob storage are outside v0.1.

## Open Questions

- Should selected public issue titles be permitted as metric labels, or should all content-derived labels remain prohibited?
