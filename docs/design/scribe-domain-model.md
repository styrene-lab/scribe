+++
id = "d608e746-2624-4f32-ae1a-a35e212bca84"
kind = "design_node"
title = "Scribe Team Domain Model"
tags = ["design", "domain", "workspace", "engagement"]

[data]
title = "Scribe Team Domain Model"
status = "resolved"
issue_type = "design"
priority = 1
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["558e2f46-63d5-4b59-9b00-9090c2325ec4", "ffc9b33a-5402-46ad-9525-a7a8ee1e0bff"]
open_questions = []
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

## Gate 2 aggregate decision

Workspace is the structural security, tenancy, and deletion boundary from schema version 1. Every authoritative and derived row carries `workspace_id`; repository interfaces require it rather than accepting an optional filter.

### Aggregate roots and invariants

#### Workspace

Owns name, lifecycle, membership references, installation references, and policy defaults.

- A workspace is `active`, `suspended`, `archiving`, or `deleted`.
- Suspension blocks commands and integration mutation but permits authorized read/export.
- Deletion is an explicit asynchronous purge workflow with audit evidence; it is never a cascading SQL accident.
- No domain object may move between workspaces. Cross-workspace duplication creates a new object with an explicit external reference.

#### Provider installation

Owns provider kind, base URL, immutable authority ID, credential reference, installation health, and discovered capabilities.

- Raw credentials are never fields on this aggregate.
- Credential rotation does not change authority identity.
- Suspension or auth failure marks bound sources degraded; it does not delete observations.
- Removing an installation requires explicit policy for retained observations and repository bindings.

#### Repository binding

Associates one workspace with one provider-native repository through an installation.

- The same provider repository may be bound to several workspaces, but each binding is independent and does not confer cross-workspace visibility.
- Within one workspace, an installation/native-repository pair is unique.
- Repository rename or transfer changes locator metadata while stable provider repository identity remains constant.
- Only workspace administrators create, suspend, or remove bindings in v0.1.

#### Engagement

Owns a Scribe-native cross-repository delivery container: title, goal/summary, lifecycle, owners, repository-binding membership, and work relations.

Lifecycle:

```text
draft → active → completed → archived
          ↘ cancelled → archived
```

- Completed/cancelled engagements remain queryable and may be reopened before archive.
- Archived engagements are read-only and excluded from default Attention views.
- One repository binding may participate in many engagements.
- One provider work item may relate to many engagements; Scribe never changes provider ownership by attaching it.
- Engagement deletion is not supported in v0.1; workspace purge or a later retention policy handles permanent removal.

#### Human annotation

Annotations are Scribe-owned coordination records attached to an engagement, not synchronized provider comments.

- The initial model is append-only with author, timestamp, body, and optional supersedes/redacts reference.
- Editing creates a replacement revision; redaction retains author/time/reason audit metadata while removing body from ordinary projections.
- Annotations do not participate in the v0.1 work search index.

#### Saved view

Owns user/workspace query configuration. It references the versioned query schema and may be private or workspace-shared. Invalidated filters fail visibly after schema evolution; they are not silently reinterpreted.

### Retention and purge

- Archived engagements and non-redacted annotation revisions are retained indefinitely during dogfood. The expected lab volume is small, and deleting coordination history before operating evidence exists would be irreversible without meaningful cost reduction.
- Archive removes an engagement from default active/Attention projections but does not start a deletion timer.
- Explicit annotation redaction removes ordinary body access while retaining author, timestamps, revision chain, reason, and body digest in audit evidence.
- Workspace purge is the only v0.x permanent-deletion path. It removes Scribe-owned domain content and derived projections after an administrator confirmation plus successful pre-purge export; provider-owned source retention follows the binding/observation policy.
- Retention is reviewed after 90 days of dogfood evidence or when backup size, privacy obligations, or operator policy produces a concrete deletion requirement. Any later automatic policy must be prospective, visible, export-aware, and auditable.

### Authoritative versus derived state

| State | Authority | Rebuildable |
|---|---|---|
| Workspace, membership, installation metadata, bindings, engagements, annotations, saved views | Scribe domain | No |
| Provider observations and source cursors | Provider-derived retained evidence | Re-fetchable, but retained for degraded operation |
| Current work projection, search documents, attention reasons, activity projection | Derived | Yes |
| Audit trail | Append-only operational evidence | No |
| Notification delivery state | Deferred | N/A in v0.1 |

### Actor treatment

Scribe membership links a Signum subject to a workspace role. Provider actor links use immutable provider subjects and are not automatically members. Agent/service actors are separate identities and have no human role by default. Any later agent command records both the executing service actor and the delegating human/policy grant.

## Resolved decisions

- Workspace is structural tenancy from the first migration.
- Provider installation and repository binding are separate aggregates with separate lifecycles.
- Repository bindings may participate in several engagements; provider repositories may be independently bound in several workspaces.
- Engagements are Scribe-native coordination containers and never become provider issue owners.
- Human annotations are append-only Scribe coordination records, not mirrored comments.
- Attention, activity, search, and current-work rows are derived and rebuildable.
- Agent identities receive no authority from identity equivalence alone.
- Permanent engagement deletion is deferred; archive is the v0.1 terminal user action.
- Archived engagements and annotation revisions have no time-based dogfood expiry; only explicit redaction or confirmed workspace purge removes content, with retention revisited after 90 days of evidence or a concrete obligation.

## Open Questions

None for Gate 2. Reopen retention when dogfood evidence or a concrete privacy/operator obligation exists.
