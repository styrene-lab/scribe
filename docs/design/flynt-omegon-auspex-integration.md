+++
title = "Flynt, Omegon, and Auspex Integration Boundaries"
tags = ["design","integration","flynt","omegon","auspex"]
+++

+++
id = "aef5caf6-93c9-4089-a8df-4992b80cc742"
kind = "design_node"

[data]
title = "Flynt, Omegon, and Auspex Integration Boundaries"
status = "seed"
issue_type = "design"
priority = 2
parent = "scribe-forge-workbench"
dependencies = []
open_questions = []
+++

## Overview

# Flynt, Omegon, and Auspex Integration Boundaries

# Flynt, Omegon, and Auspex Integration Boundaries

Define how the surrounding Styrene products consume and contribute work without collapsing their responsibilities.

## Boundaries

- Flynt: single-project knowledge, notes, boards, and repository-local `styrene-work` views; optional links to Scribe engagements.
- Omegon: execution runtime, OpenSpec, plans, agent tasks, and repository-local Workbench; publishes observations and execution relations.
- Auspex: agent/runtime operations and telemetry; deep-links to related Scribe work rather than becoming a team project manager.
- Scribe: distributed team workbench, cross-repo coordination, provider integrations, shared activity, and authority-routed commands.

## Required contracts

- Shared `styrene-work` IDs, relations, actor identities, and snapshot semantics.
- Bounded APIs/tools for querying and associating work.
- Deep-link and handoff conventions.
- Agent actions with explicit actor provenance and workspace authorization.
- Offline/local behavior when Scribe is unavailable.

Remove the obsolete assumption that a Codex/Flynt vault is Scribe's canonical UI or storage interface.

## Open Questions
