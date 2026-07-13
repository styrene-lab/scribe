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
dependencies = []
open_questions = []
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

## Open Questions

- [assumption] Deterministic rule-based attention is sufficient for the initial team.
- Which fields are materialized versus computed at query time?
- What consistency lag is acceptable after webhook ingestion or permission revocation?
- Does search include provider comments, code, specifications, and agent output, or only normalized work metadata?
- How are duplicate/mirrored objects represented in counts and rankings?
- Which projection rules are workspace-configurable without creating an arbitrary workflow engine?

