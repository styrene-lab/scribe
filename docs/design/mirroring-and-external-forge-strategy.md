+++
id = "2a95d28f-1481-4856-ba31-544f92175f71"
kind = "design_node"
title = "Mirroring and External Forge Strategy"
tags = ["design", "mirroring", "integration"]

[data]
title = "Mirroring and External Forge Strategy"
status = "seed"
issue_type = "design"
priority = 2
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["ffc9b33a-5402-46ad-9525-a7a8ee1e0bff", "56333c93-ec63-45c1-82ee-efda08881e59", "c9a29dd4-be77-418f-be0e-775467936605"]
open_questions = [
  "[assumption] Bidirectional work-item synchronization is required rather than link-only federation for the initial product.",
  "Which forge is canonical for each Styrene repository during migration?",
  "Are comments, attachments, reactions, milestones, and cross-references synchronized or linked only?",
  "How are deletes, force-pushes, repository transfers, and provider outages reconciled?",
  "What user-visible operation resolves an irreducible conflict?"
]
+++

## Overview

# Mirroring and External Forge Strategy

Define how Styrene Forge interoperates with GitHub, GitLab, and other targeted platforms without confusing synchronization with authority.

## Scope

- Distinguish Git repository mirroring, work-item synchronization, linked-but-independent objects, and true logical equivalence.
- Choose canonical authority per object and make directionality explicit.
- Define conflict handling for title, body, labels, state, comments, and identity mappings.
- Decide which provider features cannot be represented losslessly and how degradation is surfaced.
- Define webhook relay boundaries and reconciliation schedules.
- Preserve native links and audit every propagated mutation.
- Prevent sync loops through origin markers, idempotency, and revision tracking.

The current content-hash/mtime task-file loop is insufficient for distributed provider synchronization and should survive only as a compatibility bridge if still useful.

## Adversarial Review Findings

- **Finding 1:** Bidirectional synchronization is the highest-risk subsystem and may not be needed for the first Workbench value proposition.
- **Finding 2:** Origin markers alone are unreliable when providers strip metadata; loop prevention needs durable mapping plus mutation fingerprints.
- **Finding 3:** Git repository mirroring belongs to forge/VCS operations unless Scribe has a concrete control-plane responsibility beyond observation.
- **Finding 4:** Identity and label mappings are many-to-many and cannot be treated as simple field conflicts.

## Open Questions

- [assumption] Bidirectional work-item synchronization is required rather than link-only federation for the initial product.
- Which forge is canonical for each Styrene repository during migration?
- Are comments, attachments, reactions, milestones, and cross-references synchronized or linked only?
- How are deletes, force-pushes, repository transfers, and provider outages reconciled?
- What user-visible operation resolves an irreducible conflict?
