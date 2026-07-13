+++
id = "558e2f46-63d5-4b59-9b00-9090c2325ec4"
kind = "design_node"
title = "Product Boundary and Workbench Experience"
tags = ["design", "product", "ux"]

[data]
title = "Product Boundary and Workbench Experience"
status = "resolved"
issue_type = "design"
priority = 1
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = []
open_questions = []
+++

## Overview

# Product Boundary and Workbench Experience

Define Scribe's product contract, users, information architecture, and boundaries relative to Styrene Work, Forgejo, Hub, Flynt, Omegon, and Auspex.

## Scope

- Canonical product statement and terminology.
- Primary personas: team member, maintainer/reviewer, team lead, workspace administrator, and agent operator.
- Initial workbench surfaces: Attention, Engagements, Work, Repositories, Team, and Integration Health.
- High-value workflows: cross-repo initiatives, unified review queue, issue→spec→execution→PR→release trace, stale-source handling, and human/agent activity.
- Explicit non-goals: generic document editor, VCS implementation, CI engine, agent fleet console, billing, timesheets, arbitrary workflow builder, or SAFe portfolio suite.
- Browser-first responsive experience with API-level support for other clients.

## Rewrite implications

Existing repository and manifest descriptions that call Scribe a sync engine must be replaced. Codex/Flynt must no longer be presented as Scribe's primary UI or canonical backing store.

## Adversarial Review Findings

- **Finding 1:** Five personas and six surfaces are too broad for an MVP without ranking one primary job-to-be-done.
- **Finding 2:** The node omitted onboarding, empty states, degraded/offline states, permission-denied behavior, and mobile priorities.
- **Finding 3:** ‘Distributed teams’ needs an operational definition: remote over the internet, intermittently connected over Styrene mesh, or merely multi-repository.
- **Finding 4:** The product must distinguish observed state, authoritative state, pending mutation, stale state, and inferred state in user language.

## MVP product decision

The primary MVP persona is a **Styrene maintainer coordinating one delivery across several repositories**. The job to improve is not generic issue editing; it is answering, from one trustworthy view:

- What work belongs to this engagement?
- Which repository and authority owns each item?
- What needs attention and why?
- Is the displayed state current, stale, inferred, or pending?
- Where should the maintainer go to perform a native operation?

The first browser workflow is Attention → Engagement detail → native Forgejo issue. A dedicated browser surface is justified because neither Forgejo nor Flynt owns a cross-repository, cross-authority workspace. The first release must still degrade into native deep links rather than cloning provider screens.

### v0.1 ownership

Scribe owns:

- workspace and membership boundary,
- engagements and repository bindings,
- saved work projection and attention reasons,
- source-health observations,
- later, human coordination annotations explicitly attached to an engagement.

Scribe does not own provider issue discussion in v0.1. Issue body, comments, reactions, attachments, labels, assignment, and state remain Forgejo-native. Scribe links to the native issue for those operations.

### Required user-visible state vocabulary

| State | Meaning |
|---|---|
| Current | Successfully observed within the configured freshness threshold. |
| Stale | Last-known-good provider state retained after threshold expiry or refresh failure. |
| Inferred | Normalized or attention field derived by a named deterministic rule. |
| Pending | A later command was accepted locally but not yet reconciled with authority. |
| Conflicted | Authority rejected the expected revision or current state. |
| Unavailable | No trustworthy observation exists for the source. |

A source outage must never render as “no work.” Empty, stale, permission-denied, and unavailable are distinct experience states.

### Provider surface policy

Reproduce only the information required for cross-repository coordination: issue identity/title, lifecycle, assignees, labels, attention reason, authority, freshness, and engagement relation. Deep-link to Forgejo for full issue detail, discussion, editing, repository settings, labels/milestones, CI, releases, and administration.

### Initial responsive and onboarding posture

- Desktop is the primary coordination surface; the supported responsive floor is 320 px for read/navigation flows.
- Mobile v0.1 supports Attention, Engagement detail, freshness disclosure, and native deep links; workspace/provider administration may require a wider viewport.
- First-run setup must distinguish missing installation, invalid credentials, no bound repositories, empty repository, permission denied, refresh in progress, and provider unavailable.
- A seeded demonstration engagement is required for acceptance; empty-state polish cannot substitute for realistic work.
- Current state requires a successful observation within 15 minutes under normal Hub conditions. At 15 minutes without a successful refresh, the source and every dependent projection visibly become stale; an explicit refresh failure may mark stale earlier while retaining last-known-good data.

## Resolved decisions

- The maintainer coordinating cross-repository delivery is the primary MVP persona.
- Browser-first is selected because the defining workflow crosses repository and provider boundaries.
- Scribe owns engagement-level coordination, not Forgejo issue discussion.
- Native Forgejo screens remain authoritative for issue operations and repository administration.
- Desktop is primary, while mobile read/navigation remains supported from 320 px.
- Current, stale, inferred, pending, conflicted, and unavailable are distinct product states.
- Fifteen minutes without successful normal-operation observation is the dogfood stale threshold; explicit refresh failure may surface staleness sooner.

## Open Questions

None for the v0.1 product boundary. Reopen when dogfood evidence changes the primary job or freshness objective.
