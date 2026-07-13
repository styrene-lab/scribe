+++
title = "Workbench API and Realtime Contract"
tags = ["design","api","realtime"]
+++

+++
id = "19da03dc-35e0-4301-95ec-9101e040ee8b"
kind = "design_node"

[data]
title = "Workbench API and Realtime Contract"
status = "seed"
issue_type = "design"
priority = 2
parent = "scribe-forge-workbench"
dependencies = []
open_questions = []
+++

## Overview

# Workbench API and Realtime Contract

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

## Open Questions
