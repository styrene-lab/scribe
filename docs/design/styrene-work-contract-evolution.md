+++
id = "ffc9b33a-5402-46ad-9525-a7a8ee1e0bff"
kind = "design_node"
title = "Styrene Work Contract Evolution for Scribe"
tags = ["design", "styrene-work", "contracts"]

[data]
title = "Styrene Work Contract Evolution for Scribe"
status = "exploring"
issue_type = "design"
priority = 1
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["558e2f46-63d5-4b59-9b00-9090c2325ec4"]
open_questions = [
  "[assumption] The neutral model can remain useful without becoming the least-common-denominator domain model.",
  "Which fields are normative core fields versus typed facets or provider extensions?",
  "How are globally stable IDs minted, remapped, tombstoned, and restored?",
  "Does a snapshot represent one workspace, one authority, or an access-filtered projection?",
  "How are relation integrity and authorization enforced when endpoints belong to different sources?",
  "What compatibility promise begins with the first Scribe consumer release?"
]
+++

## Overview

# Styrene Work Contract Evolution for Scribe

Specify the provider-neutral contracts Scribe needs from `styrene-work` before either repository declares a stable consumer contract.

## Required investigations

- Extensible authority identity: normalized authority kind plus concrete provider/instance/workspace identity.
- Stable actor references for humans, teams, bots, and agents across provider-local identities.
- Work-kind and facet coverage for issues, pull requests, reviews, checks, builds, releases, deployments, specifications, incidents, and executions.
- Explicit mirror, equivalence, duplicate, supersession, and canonical-object semantics.
- Mutation command envelopes with capability checks, expected revisions, idempotency keys, actor provenance, and conflict results.
- Pagination, cursors, incremental refresh, source watermarks, rate-limit state, and durable last-known-good snapshots.
- Event/change feed contracts alongside immutable snapshots.
- Versioned serialization fixtures and cross-language projections.

Scribe must contribute general contracts upstream rather than hiding incompatible shadow types in this repository.

## Adversarial Review Findings

- **Finding 1:** The existing closed authority enum cannot route mutations to concrete installations and is a release blocker.
- **Finding 2:** Actor identity, tenancy/workspace scope, tombstones, deletion, confidentiality, and visibility were missing from the contract list.
- **Finding 3:** Snapshot generation is not enough for resumable clients; stable cursors and retention semantics are required.
- **Finding 4:** Mirror/equivalence must not collapse distinct provider objects or create ambiguous canonical ownership.
- **Finding 5:** Provider-neutral mutation semantics may be impossible for some operations; adapters need capability-specific native commands or explicit degradation.

## Open Questions

- [assumption] The neutral model can remain useful without becoming the least-common-denominator domain model.
- Which fields are normative core fields versus typed facets or provider extensions?
- How are globally stable IDs minted, remapped, tombstoned, and restored?
- Does a snapshot represent one workspace, one authority, or an access-filtered projection?
- How are relation integrity and authorization enforced when endpoints belong to different sources?
- What compatibility promise begins with the first Scribe consumer release?
