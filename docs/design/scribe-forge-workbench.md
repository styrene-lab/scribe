+++
title = "Scribe — Styrene Forge Workbench"
tags = ["design","epic","scribe","forge-workbench"]
+++

+++
id = "12310d63-358d-424c-a679-0f4dcde22ac5"
kind = "design_node"

[data]
title = "Scribe — Styrene Forge Workbench"
status = "exploring"
issue_type = "epic"
priority = 0
dependencies = []
open_questions = []
+++

## Overview

# Scribe — Styrene Forge Workbench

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

## Open Questions
