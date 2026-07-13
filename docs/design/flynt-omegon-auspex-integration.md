+++
id = "aef5caf6-93c9-4089-a8df-4992b80cc742"
kind = "design_node"
title = "Flynt, Omegon, and Auspex Integration Boundaries"
tags = ["design", "integration", "flynt", "omegon", "auspex"]

[data]
title = "Flynt, Omegon, and Auspex Integration Boundaries"
status = "seed"
issue_type = "design"
priority = 2
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["ffc9b33a-5402-46ad-9525-a7a8ee1e0bff", "19da03dc-35e0-4301-95ec-9101e040ee8b", "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e"]
open_questions = [
  "[assumption] Flynt and Omegon can consume the same work contract without requiring Scribe availability for local operation.",
  "Who creates and owns links between local plans/executions and Scribe engagements?",
  "What happens to queued local contributions when Scribe is offline or access is revoked?",
  "Which Scribe actions are exposed to agents by default versus requiring explicit delegation?",
  "What deep-link URI contract works across web, desktop, terminal, and repository paths?",
  "Does Auspex consume Scribe activity directly or only navigate to it?"
]
+++

## Overview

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

## Adversarial Review Findings

- **Finding 1:** ‘Publishes observations’ lacks a transport, authentication, revision, and retry contract.
- **Finding 2:** Offline local operation and eventual association can create duplicate IDs and unauthorized relations unless reconciliation is explicit.
- **Finding 3:** Shared semantic types do not imply shared UI projections; each product needs a bounded view contract.
- **Finding 4:** Agent-created relations and mutations require attribution to both service identity and delegating human.

## Open Questions

- [assumption] Flynt and Omegon can consume the same work contract without requiring Scribe availability for local operation.
- Who creates and owns links between local plans/executions and Scribe engagements?
- What happens to queued local contributions when Scribe is offline or access is revoked?
- Which Scribe actions are exposed to agents by default versus requiring explicit delegation?
- What deep-link URI contract works across web, desktop, terminal, and repository paths?
- Does Auspex consume Scribe activity directly or only navigate to it?
