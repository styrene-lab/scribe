+++
id = "80baa185-9b1d-4886-9eb8-0aa9c5a65b02"
kind = "design_node"
title = "Unified Work Projection, Search, and Attention Semantics"
tags = ["design", "projection", "search", "attention"]

[data]
title = "Unified Work Projection, Search, and Attention Semantics"
status = "exploring"
issue_type = "design"
priority = 1
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["558e2f46-63d5-4b59-9b00-9090c2325ec4", "ffc9b33a-5402-46ad-9525-a7a8ee1e0bff", "d608e746-2624-4f32-ae1a-a35e212bca84", "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e"]
open_questions = [
  "Which fields are materialized versus computed at query time?",
  "What consistency lag is acceptable after webhook ingestion or permission revocation?",
  "Which projection rules are workspace-configurable without creating an arbitrary workflow engine?",
]
+++

## Overview

# Unified Work Projection, Search, and Attention Semantics

Define the read model that turns heterogeneous provider and runtime observations into useful, explainable team views without erasing native semantics.

## Scope

- Workspace-scoped current-work projection over immutable source observations.
- Stable sorting, filtering, grouping, cursor pagination, and full-text search.
- Source-aware lifecycle, assignee, review, CI, release, freshness, and capability fields.
- Attention reasons such as review requested, blocked dependency, failed check, stale source, conflicted mutation, and overdue follow-up.
- Explainability: every ranking or badge must identify the observation and rule that produced it.
- Rebuild, backfill, schema-version, and consistency behavior for derived projections.
- Authorization-filtered indexing and safe removal after access revocation.

## Adversarial Review Findings

- **Finding 1:** The Workbench's central value proposition depends on this projection, but it was previously diffused across domain, API, and UI nodes with no owner.
- **Finding 2:** A generic normalized state can conceal provider-native meaning; native values and inference provenance must remain available.
- **Finding 3:** Attention ranking can silently become policy. Deterministic, inspectable rules should precede learned or opaque scoring.
- **Finding 4:** Search indexes are a data-leak boundary; authorization and revocation behavior must be proven independently of API filtering.

## Initial projection decision

The first projection is deterministic and issue-focused. It materializes one current row per authoritative Forgejo issue observation and never merges provider objects based on matching title, body, or labels.

### Materialized fields

- workspace, installation, repository, engagement membership, authority, and source identity
- native issue ID/number, title, state, URL, labels, author, assignees, created/updated timestamps
- normalized lifecycle category plus unmodified native state
- provider revision evidence and observation timestamp
- source freshness, stale reason, last-success time, and projection schema version
- deterministic attention reasons

Issue bodies remain in the observation store and are fetched for detail views; they are excluded from the first full-text index to reduce leakage and index churn. Comments, code, agent output, and specifications are outside the first index.

### Initial attention rules

Attention is an unordered set of reasons, not an opaque score:

- `source_stale` — the repository source is beyond its freshness threshold or its last reconciliation failed
- `blocked` — native blocked label or an explicit blocking relation is present
- `unassigned_active` — open/active issue has no assignee
- `recently_changed` — provider update occurred inside a fixed display window
- `conflicted_command` — a later mutation proof has unresolved conflict/indeterminate state

The UI may group by severity and recency, but it must show the reason and source evidence. No learned ranking, per-workspace formula language, or decay score ships in v0.1.

### Consistency and authorization

- Every query is workspace-scoped before filters are applied.
- Search documents are keyed by workspace and repository grant; revocation deletes or tombstones index entries in the same reconciliation transaction that removes them from current projections.
- API responses expose projection generation and per-source watermarks. Generation does not imply all sources were observed simultaneously.
- Mirrored or equivalent objects remain separate rows in v0.1; deduplicated counts are deferred until explicit equivalence contracts exist.
- Projection state is entirely rebuildable from Scribe domain state and retained observations.

## Resolved decisions

- Deterministic reason codes precede scoring.
- Only normalized issue metadata is searchable initially; issue bodies and comments are not indexed.
- Provider-native state and inference provenance remain visible.
- Access-filtered indexing is structural, not an API post-filter.
- Duplicate/equivalent items are not automatically collapsed.

## Open Questions

- Which fields are materialized versus computed at query time?
- What consistency lag is acceptable after webhook ingestion or permission revocation?
- Which projection rules are workspace-configurable without creating an arbitrary workflow engine?

