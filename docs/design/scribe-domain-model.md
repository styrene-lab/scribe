+++
id = "d608e746-2624-4f32-ae1a-a35e212bca84"
kind = "design_node"
title = "Scribe Team Domain Model"
tags = ["design", "domain", "workspace", "engagement"]

[data]
title = "Scribe Team Domain Model"
status = "exploring"
issue_type = "design"
priority = 1
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["558e2f46-63d5-4b59-9b00-9090c2325ec4", "ffc9b33a-5402-46ad-9525-a7a8ee1e0bff"]
open_questions = [
  "[assumption] Workspace is the durable security and tenancy boundary from the first schema version.",
  "Can a repository binding belong to several engagements and workspaces, and who may create that association?",
  "What is an engagement’s lifecycle and archival/deletion behavior?",
  "Are annotations mutable records, append-only events, or provider-synchronized comments?",
  "Which derived attention/activity records may be rebuilt and which are authoritative user state?",
  "How are agent identities represented without granting them implicit human authority?"
]
+++

## Overview

# Scribe Team Domain Model

Define the application-owned objects that turn neutral work observations into a useful team workbench.

## Candidate aggregates

- Workspace and membership.
- Provider installation and repository binding.
- Engagement/initiative and its goals, status, repository scope, owners, and time horizon.
- Cross-source relation and annotation.
- Saved view, filter, grouping, and attention policy.
- Team activity entry and human-authored status summary.
- Notification preference and delivery state.

## Rules

Scribe owns coordination metadata, not provider-owned issue/PR truth. Provider identifiers and revisions must remain intact. Engagements should evolve from the current configuration structs into persisted aggregates without losing stable IDs. Domain types must not depend on GitHub/Forgejo DTOs, UI view models, SQL rows, or the obsolete Codex task model.

## Adversarial Review Findings

- **Finding 1:** Candidate aggregates were listed without invariants, ownership boundaries, lifecycle transitions, or aggregate roots.
- **Finding 2:** Workspace isolation must be structural, not an optional filter added when PostgreSQL arrives.
- **Finding 3:** Provider installation and repository binding have different credential, permission, and deletion lifecycles and should not be conflated.
- **Finding 4:** Saved views, notifications, activity, and annotations combine authoritative and derived data and require separate retention/rebuild rules.

## Open Questions

- [assumption] Workspace is the durable security and tenancy boundary from the first schema version.
- Can a repository binding belong to several engagements and workspaces, and who may create that association?
- What is an engagement’s lifecycle and archival/deletion behavior?
- Are annotations mutable records, append-only events, or provider-synchronized comments?
- Which derived attention/activity records may be rebuilt and which are authoritative user state?
- How are agent identities represented without granting them implicit human authority?
