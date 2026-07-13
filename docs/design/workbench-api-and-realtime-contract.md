+++
id = "19da03dc-35e0-4301-95ec-9101e040ee8b"
kind = "design_node"
title = "Workbench API and Realtime Contract"
tags = ["design", "api", "realtime"]

[data]
title = "Workbench API and Realtime Contract"
status = "seed"
issue_type = "design"
priority = 2
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["d608e746-2624-4f32-ae1a-a35e212bca84", "04709955-b2e6-44b8-9259-be26d692bf91", "c9a29dd4-be77-418f-be0e-775467936605", "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e"]
open_questions = [
  "[assumption] A single public API can serve browser, agent, local-project, and automation clients without privilege or shape leakage.",
  "Is realtime delivered by SSE, WebSocket, or both, and what resume cursor is guaranteed?",
  "What is the versioning and deprecation policy for API and event schemas?",
  "How are field-level visibility and redaction represented?",
  "Which queries require full-text search and what consistency is promised?",
  "How are expensive/unbounded filters costed and limited?"
]
+++

## Overview

# Workbench API and Realtime Contract

Define a renderer-neutral application API shared by the browser UI, Omegon tools, Flynt integrations, automation, and future clients.

## Scope

- Versioned HTTP API for workspaces, engagements, work queries, repositories, team state, activity, integrations, and commands.
- Cursor pagination, stable filtering/sorting, sparse/expanded representations, and explicit freshness metadata.
- Realtime event stream for snapshot generations, source health, job progress, activity, and command outcomes.
- Authentication, authorization, CSRF protection, origin policy, rate limits, and request IDs.
- OpenAPI 3.1 contract derived from scenarios before implementation.
- Compatibility/version negotiation for independently released clients.
- Bounded agent-facing projections rather than dumping whole workspaces into model context.

The API must not expose SQL rows or provider DTOs as its stable public schema.

## Adversarial Review Findings

- **Finding 1:** Browser sessions, automation tokens, and agent delegation have different threat models and should share domain services, not necessarily one auth envelope.
- **Finding 2:** Realtime must define resumption, gap detection, backpressure, authorization changes, and snapshot rebase behavior.
- **Finding 3:** OpenAPI does not specify event-stream semantics; an AsyncAPI or equivalent event contract may be required.
- **Finding 4:** A generic work query can become an accidental denial-of-service surface without bounded complexity.

## Open Questions

- [assumption] A single public API can serve browser, agent, local-project, and automation clients without privilege or shape leakage.
- Is realtime delivered by SSE, WebSocket, or both, and what resume cursor is guaranteed?
- What is the versioning and deprecation policy for API and event schemas?
- How are field-level visibility and redaction represented?
- Which queries require full-text search and what consistency is promised?
- How are expensive/unbounded filters costed and limited?
