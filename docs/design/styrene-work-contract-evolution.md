+++
title = "Styrene Work Contract Evolution for Scribe"
tags = ["design","styrene-work","contracts"]
+++

+++
id = "ffc9b33a-5402-46ad-9525-a7a8ee1e0bff"
kind = "design_node"

[data]
title = "Styrene Work Contract Evolution for Scribe"
status = "exploring"
issue_type = "design"
priority = 1
parent = "scribe-forge-workbench"
dependencies = []
open_questions = []
+++

## Overview

# Styrene Work Contract Evolution for Scribe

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

## Open Questions
