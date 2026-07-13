+++
id = "c9a29dd4-be77-418f-be0e-775467936605"
kind = "design_node"
title = "Authority-Routed Commands and Conflict Handling"
tags = ["design", "commands", "authority", "conflicts"]

[data]
title = "Authority-Routed Commands and Conflict Handling"
status = "seed"
issue_type = "design"
priority = 2
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["ffc9b33a-5402-46ad-9525-a7a8ee1e0bff", "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e", "56333c93-ec63-45c1-82ee-efda08881e59", "04709955-b2e6-44b8-9259-be26d692bf91"]
open_questions = [
  "[assumption] Provider revision tokens are strong enough for optimistic concurrency on every initial mutation.",
  "Which operations are synchronous, queued, compensatable, or never safe to retry?",
  "How long is an idempotency key retained and what request fields bind to it?",
  "Can an actor delegate authority to an agent, and how is scope and expiry expressed?",
  "What UX is required for an indeterminate result?",
  "Are bulk commands part of the first contract or explicitly forbidden?"
]
+++

## Overview

# Authority-Routed Commands and Conflict Handling

Define safe mutations from the Scribe UI and API to Scribe-owned or provider-owned work.

## Scope

- Command envelope: target, authority, capability, expected revision, actor, idempotency key, and payload.
- Authorization and capability evaluation before dispatch.
- Provider-specific execution without mutating aggregate snapshots directly.
- Applied, rejected, conflicted, unavailable, and indeterminate outcomes.
- Optimistic UI behavior and reconciliation after provider acknowledgement.
- Audit trail and correlation IDs across user action, job, provider request, webhook, and resulting snapshot.
- Recovery for timeouts where the remote provider may have applied the change.
- Initial narrow mutation set: state, assignment, title/body, relation, and archive.

No generic write API should ship until conflict and authority behavior is testable.

## Adversarial Review Findings

- **Finding 1:** ‘Archive’ and relation mutation are not uniformly provider concepts and must be capability/native-command specific.
- **Finding 2:** Authorization must be checked both against Scribe policy and current provider permission; cached capability is not sufficient proof.
- **Finding 3:** Timeout recovery needs read-after-write reconciliation keyed by a mutation fingerprint, not blind retry.
- **Finding 4:** Commands affecting several authorities cannot be atomic and require saga/partial-success semantics or prohibition.

## Open Questions

- [assumption] Provider revision tokens are strong enough for optimistic concurrency on every initial mutation.
- Which operations are synchronous, queued, compensatable, or never safe to retry?
- How long is an idempotency key retained and what request fields bind to it?
- Can an actor delegate authority to an agent, and how is scope and expiry expressed?
- What UX is required for an indeterminate result?
- Are bulk commands part of the first contract or explicitly forbidden?
