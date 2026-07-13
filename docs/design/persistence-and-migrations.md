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
  "[assumption] SQLite write concurrency and storage locality are sufficient for the initial Hub deployment.",
  "What are the durability, recovery-point, and recovery-time objectives?",
  "Which provider payloads must be retained for replay versus discarded after normalization?",
  "How are tenant/workspace keys represented and enforced in every table and query?",
  "Can SQLite and PostgreSQL share migrations and semantics without a leaky lowest-common-denominator abstraction?",
  "How is rollback handled after a destructive or one-way migration?"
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

## Open Questions

- [assumption] SQLite write concurrency and storage locality are sufficient for the initial Hub deployment.
- What are the durability, recovery-point, and recovery-time objectives?
- Which provider payloads must be retained for replay versus discarded after normalization?
- How are tenant/workspace keys represented and enforced in every table and query?
- Can SQLite and PostgreSQL share migrations and semantics without a leaky lowest-common-denominator abstraction?
- How is rollback handled after a destructive or one-way migration?
