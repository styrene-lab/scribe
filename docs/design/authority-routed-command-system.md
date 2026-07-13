+++
title = "Authority-Routed Commands and Conflict Handling"
tags = ["design","commands","authority","conflicts"]
+++

+++
id = "c9a29dd4-be77-418f-be0e-775467936605"
kind = "design_node"

[data]
title = "Authority-Routed Commands and Conflict Handling"
status = "seed"
issue_type = "design"
priority = 2
parent = "scribe-forge-workbench"
dependencies = []
open_questions = []
+++

## Overview

# Authority-Routed Commands and Conflict Handling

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

## Open Questions
