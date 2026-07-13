+++
title = "Persistence, Indexing, and Migration Architecture"
tags = ["design","storage","sqlite","migration"]
+++

+++
id = "a71d4303-ee03-418e-aa6f-7a39117a6c36"
kind = "design_node"

[data]
title = "Persistence, Indexing, and Migration Architecture"
status = "seed"
issue_type = "design"
priority = 2
parent = "scribe-forge-workbench"
dependencies = []
open_questions = []
+++

## Overview

# Persistence, Indexing, and Migration Architecture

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

## Open Questions
