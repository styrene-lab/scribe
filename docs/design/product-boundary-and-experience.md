+++
id = "558e2f46-63d5-4b59-9b00-9090c2325ec4"
kind = "design_node"
title = "Product Boundary and Workbench Experience"
tags = ["design", "product", "ux"]

[data]
title = "Product Boundary and Workbench Experience"
status = "exploring"
issue_type = "design"
priority = 1
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = []
open_questions = [
  "[assumption] The first operators will prefer a browser workbench over extending Forgejo or Flynt.",
  "Who is the primary MVP persona and which one workflow must become materially better than Forgejo alone?",
  "Does Scribe own discussion/comments on engagements, or only annotations and links?",
  "Which Forgejo screens must be deep-linked rather than reproduced?",
  "What explicit latency and freshness expectations do users have for cross-provider state?"
]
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

## Open Questions

- [assumption] The first operators will prefer a browser workbench over extending Forgejo or Flynt.
- Who is the primary MVP persona and which one workflow must become materially better than Forgejo alone?
- Does Scribe own discussion/comments on engagements, or only annotations and links?
- Which Forgejo screens must be deep-linked rather than reproduced?
- What explicit latency and freshness expectations do users have for cross-provider state?
