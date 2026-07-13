+++
id = "12310d63-358d-424c-a679-0f4dcde22ac5"
kind = "design_node"
title = "Scribe — Styrene Forge Workbench"
tags = ["design", "epic", "scribe", "forge-workbench"]

[data]
title = "Scribe — Styrene Forge Workbench"
status = "exploring"
issue_type = "epic"
priority = 0
dependencies = []
open_questions = [
  "[assumption] A single-team modular monolith is the correct first production topology, not merely a prototype.",
  "What measurable dogfood outcome defines the first usable Workbench release?",
  "Which subsystem is the first vertical slice, and what legacy behavior must remain available during it?",
  "What is the source-of-truth policy when Scribe, Forgejo, GitHub, and an agent runtime disagree?"
]
+++

## Overview

# Scribe — Styrene Forge Workbench

Transform Scribe from a forge issue-sync extension into the Styrene Forge team workbench and backing application. Scribe will compose multi-repository and multi-provider work through `styrene-work`, own team-level coordination state, and integrate tightly with Styrene Forge, Hub, Signum, Flynt, Omegon, and Auspex without cloning Jira or replacing Forgejo.

## Target outcomes

- A modular-monolith Scribe service suitable for the initial `styrene-hub` lab nucleus.
- A browser workbench for distributed teams spanning repositories, forges, specifications, agents, builds, and releases.
- Explicit authority, provenance, native lifecycle, revision, and conflict semantics through `styrene-work`.
- Clear single-repository affordances for Flynt and Omegon without making either the distributed team backend.
- An evolution path from SQLite/single-team deployment to PostgreSQL and distributed workers only when scale justifies it.

## Program constraints

- Preserve useful forge clients, authentication, engagement concepts, SQLite migrations, and extension tooling where sound.
- Rewrite the issue↔Codex-task-file architecture as an optional compatibility adapter rather than the product core.
- Do not duplicate Git hosting, pull requests, CI, registry, or repository administration already supplied by Forgejo.
- Do not introduce enterprise portfolio complexity without demonstrated team demand.
- Make security, observability, migrations, and failure recovery first-class from the initial deployment.

## Adversarial Review Findings

- **Finding 1:** The program had breadth but no critical path, release gates, or explicit vertical slice; a roadmap node is required.
- **Finding 2:** The phrase ‘backing application’ was underspecified: Scribe owns team coordination state, while provider-owned work remains external authority.
- **Finding 3:** The original node assumed preservation would be cheaper than replacement without requiring an evidence-based source audit.
- **Finding 4:** Multi-tenant readiness, data classification, and failure-domain boundaries must be designed early even though the first deployment is single-team.

## Open Questions

- [assumption] A single-team modular monolith is the correct first production topology, not merely a prototype.
- What measurable dogfood outcome defines the first usable Workbench release?
- Which subsystem is the first vertical slice, and what legacy behavior must remain available during it?
- What is the source-of-truth policy when Scribe, Forgejo, GitHub, and an agent runtime disagree?
