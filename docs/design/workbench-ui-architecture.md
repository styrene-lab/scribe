+++
id = "e425a35c-a7c5-4a7f-8e2e-2cf4e905a35a"
kind = "design_node"
title = "Styrene Forge Workbench UI Architecture"
tags = ["design", "ui", "dioxus", "workbench"]

[data]
title = "Styrene Forge Workbench UI Architecture"
status = "seed"
issue_type = "design"
priority = 3
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["558e2f46-63d5-4b59-9b00-9090c2325ec4", "19da03dc-35e0-4301-95ec-9101e040ee8b", "5f78db97-e768-4c53-89e2-7911790602b8"]
open_questions = [
  "[assumption] The team has enough Dioxus web expertise to ship an accessible production workbench faster than a conventional web stack.",
  "What is the first complete workflow and its required screens?",
  "Which state is URL-addressable and shareable across team members?",
  "How does the UI behave when an item disappears because access was revoked or a provider is stale?",
  "What is the minimum supported viewport and browser matrix?",
  "How are destructive and cross-authority actions confirmed and undone?"
]
+++

## Overview

# Styrene Forge Workbench UI Architecture

Build a responsive browser workbench over the application API, optimized for team attention and cross-repository traceability.

## Initial surfaces

- Attention dashboard.
- Engagement list and detail.
- Unified work table with saved views; board/grouped views after table semantics stabilize.
- Repository and integration health.
- Team assignments and review load.
- Activity and delivery trace.

## Architecture concerns

- Choose Dioxus web/full-stack versus a separate web client based on deployment, accessibility, testing, and team velocity—not ecosystem fashion.
- Shared semantic projections with API and agent tools.
- Visible authority, source, native state, writable capabilities, revision/freshness, stale warnings, and partial failure.
- Optimistic commands with explicit pending/conflict states.
- Responsive layout, keyboard navigation, accessibility, localization readiness, and durable URLs.
- Component and end-to-end test strategy.

The UI should integrate provider-native deep links rather than cloning every Forgejo screen.

## Adversarial Review Findings

- **Finding 1:** Framework selection is premature until rendering mode, deployment, auth, accessibility, and hiring/maintenance constraints are measured.
- **Finding 2:** The surface list lacks onboarding, installation setup, workspace administration, notifications, global search, and conflict resolution.
- **Finding 3:** A unified table must not erase provider-native semantics; cells need source-aware rendering and disclosure.
- **Finding 4:** Optimistic UI is unsafe for indeterminate remote commands unless pending state survives reload and reconciliation.

## Open Questions

- [assumption] The team has enough Dioxus web expertise to ship an accessible production workbench faster than a conventional web stack.
- What is the first complete workflow and its required screens?
- Which state is URL-addressable and shareable across team members?
- How does the UI behave when an item disappears because access was revoked or a provider is stale?
- What is the minimum supported viewport and browser matrix?
- How are destructive and cross-authority actions confirmed and undone?
