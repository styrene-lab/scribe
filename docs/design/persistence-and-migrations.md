+++
id = "a71d4303-ee03-418e-aa6f-7a39117a6c36"
kind = "design_node"
title = "Persistence, Indexing, and Migration Architecture"
tags = ["design", "storage", "postgresql", "backup", "migration"]

[data]
title = "Persistence, Indexing, and Migration Architecture"
status = "resolved"
issue_type = "design"
priority = 2
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["d608e746-2624-4f32-ae1a-a35e212bca84", "ffc9b33a-5402-46ad-9525-a7a8ee1e0bff", "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e"]
open_questions = []
+++

## Overview

# Persistence, Indexing, and Migration Architecture

Build an intentional PostgreSQL persistence layer for the long-lived Scribe modular monolith, with versioned migrations and removable-media backup/import as first-class operating contracts.

## Scope

- Separate authoritative Scribe domain state, provider observations/cache, sync cursors, event inbox/outbox, jobs, and derived read models.
- Use PostgreSQL as the first production authority while keeping the topology to one small primary instance.
- Define behavior-specific repository interfaces without pretending production SQL is backend-neutral.
- Define retention and compaction for provider payloads, events, audit records, and snapshots.
- Plan migration from current `issue_task_map`, `work_log`, and configuration files.
- Treat secrets as references to a secret substrate, never database plaintext.
- Define data export, workspace deletion, recovery, and schema rollback policy.

A database rewrite is justified because current SQLite tables encode issue↔task-file synchronization rather than the new application domain. Legacy SQLite is an import source, not a production schema to evolve indefinitely.

## Adversarial Review Findings

- **Finding 1:** A generic repository abstraction can conceal transaction and concurrency differences; behavior-level storage contracts are safer than pretending SQL backends are identical.
- **Finding 2:** The node lacked encryption-at-rest posture, attachment/blob handling, full-text search strategy, and database size limits.
- **Finding 3:** Event inbox/outbox, normalized observations, current projections, and audit history need explicit uniqueness and retention invariants.
- **Finding 4:** Migration from config files needs provenance and collision policy, not only dry-run and backup.

## Persistence backend decision

PostgreSQL is the target production database for the long-lived Scribe application, including the initial Hub nucleus. Modern PostgreSQL is operationally reasonable at the intended scale, and beginning with it avoids a later authoritative-data migration precisely when Scribe has accumulated years of engagements, audit evidence, identity links, and provider history.

SQLite remains valuable, but in bounded roles:

- legacy-data detection and one-way import,
- portable export/import bundles,
- deterministic fixtures and narrow unit tests,
- optional future single-user/developer mode only if it can satisfy the same domain contract without constraining production design.

SQLite is not the Hub production authority and no dual-write path is introduced.

### Why PostgreSQL now

The choice is not driven by enterprise scale. It is driven by application longevity and correctness:

- transactional inbox/outbox, jobs, audit, identities, observations, and projections share one durable relational authority;
- background reconciliation and interactive requests can use ordinary concurrent transactions without a process-wide write bottleneck;
- row-level locking, `SKIP LOCKED`, advisory locks, partial indexes, JSONB, and transactional DDL support the known runtime model directly;
- backup/restore and upgrade tooling are mature and avoid a later SQLite→PostgreSQL cutover;
- the production topology remains one application instance and one small database instance—still a lab nucleus, not a distributed platform.

### Persistence boundaries

Use behavior-specific repositories and transaction services rather than a generic CRUD/storage abstraction. Domain APIs accept opaque IDs and domain records; no SQL row, pool/connection, query fragment, driver-specific JSON type, or database error escapes the store crate.

Production migrations and queries may deliberately use PostgreSQL semantics. Portability is preserved at the domain contract, export format, and test-fixture level—not by reducing SQL to a lowest common denominator.

### Database topology

- One PostgreSQL cluster with one primary instance for v0.x; no read replicas, sharding, distributed SQL, or HA claim.
- One Scribe database and least-privilege application role.
- Separate owner/migrator role used only by controlled migration jobs.
- Schema or explicit `workspace_id` row scoping remains structural; v0.x uses shared tables with non-null workspace keys.
- One bounded application pool sized against the lab envelope; connection count is a controlled resource, not allowed to grow per job.
- PostgreSQL runs on local Hub persistent storage and is backed up to removable media through the same export pipeline used for recovery drills.

### Schema families

Every workspace-owned table contains a non-null `workspace_id`, and every uniqueness/index rule includes it unless the row is intentionally process-global.

1. **Domain:** workspaces, memberships, provider installations, repository bindings, engagements, engagement repositories, annotations/revisions, saved views.
2. **Identity/session:** identity links, hashed sessions, authorization generation, bootstrap completion.
3. **Source evidence:** source descriptors, refresh runs/watermarks, retained normalized observations, tombstones, minimal encrypted/raw diagnostic payload references when explicitly retained.
4. **Coordination:** engagement-work relations and later cross-authority relations.
5. **Runtime:** webhook inbox, durable jobs, idempotency/mutation records, transactional outbox.
6. **Derived:** current work projection, attention reasons, search index, activity projection.
7. **Audit:** append-only hash-chained events and export checkpoints.

Foreign keys prevent cross-workspace parent/child references through composite keys where practical. Repository methods require `WorkspaceId`; request handlers receive no unscoped domain-query API. PostgreSQL row-level security is defense in depth to evaluate before supporting more than one trust domain, not a substitute for scoped application contracts in v0.x.

### Provider payload retention

- Canonical retained evidence is normalized observation plus provenance, revision/digest, source cursor, and selected typed facet.
- Raw webhook bodies remain in the inbox only through signature verification, normalization, and successful projection, then are deleted within 24 hours.
- Failed/poison payloads retain a redacted or encrypted bounded body for at most 7 days with administrator-only access; secrets and authorization headers are never persisted.
- Full provider issue bodies are retained only when required for an authorized detail view and are excluded from v0.1 search. Comments and attachments are not ingested.
- Last-known-good observations remain while the repository binding exists and through the archived-engagement retention window; removing a binding starts an explicit purge/tombstone workflow.

### PostgreSQL operating settings

- Supported PostgreSQL major versions are pinned in the deployment compatibility matrix.
- TLS is required for non-local database connections; local in-cluster credentials remain secret references.
- `statement_timeout`, `lock_timeout`, and `idle_in_transaction_session_timeout` are bounded.
- Application transactions are short and instrumented; provider network calls never occur inside a database transaction.
- Jobs use durable leases and `FOR UPDATE SKIP LOCKED`; singleton maintenance/reconciliation uses scoped advisory locks where needed.
- Autovacuum remains enabled and table/index bloat, dead tuples, checkpoint pressure, connection saturation, and transaction age are observed.
- `pg_stat_statements` is enabled when the Hub package permits it, with normalized queries and no sensitive values.
- Application role cannot create schemas, alter migrations, or bypass authorization boundaries.

### Migration policy

- Monotonic numbered migrations recorded in an application schema-version table.
- Startup refuses to run against a newer schema and never silently migrates in every application replica.
- A controlled migration job uses a PostgreSQL advisory lock and a dedicated migrator role.
- Preflight checks current version, free space, backup freshness, migration compatibility, and absence of conflicting writers.
- Every authoritative-data migration has fixtures from the previous released schema.
- Destructive changes follow expand/migrate/contract across releases when binary rollback compatibility is required.
- Each migration declares minimum compatible application version and whether binary rollback is safe.
- One-way migrations require a verified pre-migration removable-media backup and restore-based rollback; dishonest down migrations are forbidden.

### Backup, export, and recovery

The primary recovery artifact is a **portable, versioned Scribe backup bundle** written to operator-mounted removable media. The application owns bundle creation and import semantics; remote/cloud/NFS destinations can later receive the same artifact without changing logical recovery.

A bundle contains:

- a consistent custom-format `pg_dump` of the Scribe database,
- schema/application/PostgreSQL version manifest,
- non-secret deployment configuration and provider descriptors,
- required external-file manifests,
- checksums and bundle format version,
- encryption metadata and restore instructions.

Requirements:

- Daily logical backup to local staging plus operator-visible status; removable-media export is the first supported off-node action.
- Immediate backup before migration/upgrade.
- Bundle encryption with a Hub secret-substrate key and checksum verification.
- Import verifies media readability, format version, checksum, available space, and supported schema before altering the target.
- Restore occurs into a fresh database, runs compatibility/migration checks, rebuilds derived projections, then switches the application after validation.
- Provider/identity credentials are reattached from the secret substrate and are never embedded in the bundle.
- PostgreSQL physical/WAL backup and PITR are deferred until measured RPO or database size makes daily logical backup insufficient.

### Removable-media workflow

- The operator mounts removable media at a configured Hub backup ingress path. v0.x supports Linux-native filesystems that provide reliable fsync, ownership, permissions, and atomic same-filesystem rename; ext4 is the reference and supported default.
- Filesystems that do not preserve those semantics, including FAT/exFAT, are rejected as direct write targets in v0.x. Cross-platform transfer can be addressed later as an additional sealed-volume/export format, not by weakening backup durability.
- The configured media label must match `SCRIBE_BACKUP_<installation-id>` and the resolved mount/device must not be the PostgreSQL data device or root filesystem. The exporter validates label, filesystem type, ownership, free space, and resolved path containment before writing.
- Scribe writes to a temporary bundle path, fsyncs data and directory metadata, verifies the complete encrypted artifact, then atomically renames it to its final name.
- A manifest records creation time, Scribe version, workspace IDs, database schema, checksum, encryption/key identifier, and restore-test status without work content.
- Export refuses unsupported filesystems or insufficient free space and never deletes older media bundles automatically in v0.x.
- Import is an explicit maintenance command with dry-run inspection before restore.
- Quarterly drills restore from removable media onto a clean database, not from the local staging copy.

### Search and blobs

Use PostgreSQL full-text search over bounded normalized metadata with workspace/repository scope in every search document and query. Revocation removes or tombstones search documents in the same transaction as current-projection changes. Issue bodies, comments, attachments, code, and agent output are not indexed in v0.1. Attachments/object blobs remain outside v0.1 and require a separate storage design.

### Legacy disposition

The audited legacy SQLite `sync.db` is empty. Preserve a schema-v3 fixture for detection. The new PostgreSQL schema never reinterprets `issue_task_map` or `work_log`. If a non-empty external installation appears before removal, provide an offline one-way SQLite export/import into engagement annotations/external references where meaning is preservable; do not dual-write.

### Size and review limits

Qualify 100,000 retained observations and 25,000 current rows with deliberate margin. Warn on database growth, autovacuum lag, long transactions, lock waits, connection saturation, backup duration, restore duration, and search-index growth. No arbitrary hard database-size limit is imposed without evidence.

## Resolved decisions

- PostgreSQL is the Hub production backend from v0.x; this is a longevity choice, not an enterprise-scale claim.
- The topology is one primary PostgreSQL instance with no HA/read-replica/sharding machinery.
- SQLite is limited to legacy import, fixtures, portable edge cases, and a possible later developer mode.
- Portability lives in domain contracts and backup bundles, not lowest-common-denominator SQL.
- Workspace scoping is structural in keys, repository APIs, and search indexes.
- Normalized observations are retained evidence; raw payload retention is bounded and minimized.
- PostgreSQL full-text search indexes normalized metadata only in v0.1.
- Removable-media encrypted bundles on ext4 are the first off-node backup and restore mechanism; direct FAT/exFAT targets are rejected until an equally durable transfer format is designed.
- Media labels follow `SCRIBE_BACKUP_<installation-id>` and export refuses the PostgreSQL/root device, path escapes, wrong ownership, insufficient capacity, or unsupported filesystem semantics.
- Migration rollback is compatibility- or restore-based; dishonest down migrations are forbidden.
- PITR and physical replication are deferred until measured requirements justify them.
- Attachments and blob storage are outside v0.1.

## Open Questions

None for the current persistence decision. Reopen when a new recovery objective, media portability requirement, or measured PostgreSQL limit appears.
