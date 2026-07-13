+++
id = "c7009afa-5f56-4217-ade2-a5f4e63b6ec3"
kind = "design_node"
title = "Cross-Authority Work Relations"
tags = ["design", "relations", "authority", "markplane"]

[data]
title = "Cross-Authority Work Relations"
status = "exploring"
issue_type = "design"
priority = 2
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = []
open_questions = [
  "[assumption] Scribe-owned relations are sufficient without writing backlink metadata into Markplane or Forgejo initially.",
  "Which relation vocabulary belongs in `styrene-work` and which remains Scribe-specific?",
  "How are relation endpoints presented when the caller can see the relation record but loses access to one endpoint?",
  "Should endpoint revision drift mark a relation stale, or only update its observation metadata?",
  "What retention policy applies to dangling relations after source deletion or repository removal?",
]
+++

## Overview

# Cross-Authority Work Relations

Define Scribe-owned coordination links among Markplane artifacts, Forgejo objects, Omegon execution evidence, and Scribe engagements without merging or transferring authority.

## Initial relations

- Engagement `contains` or `tracks` Markplane task/epic and Forgejo issue.
- Markplane task `implements` or `relates_to` Forgejo issue.
- Markplane plan `executed_by` Omegon run.
- OpenSpec change `specifies` Markplane task or Forgejo issue.
- Pull request later `implements` a task/issue.

## Invariants

- Relations do not grant visibility to either endpoint.
- A relation records workspace, author actor, creation time, relation kind, endpoint IDs, and endpoint revisions observed at creation.
- Scribe is authoritative for Scribe-created cross-source relations; provider-native or Markplane-native relations remain source observations.
- Endpoint deletion produces a visible dangling relation until explicit cleanup or retention policy; it never silently retargets.
- Matching titles, URLs, labels, or descriptions may suggest a duplicate but never create equivalence automatically.
- Relation changes are audited and use expected revision.
- Cross-workspace relations are forbidden in the lab-nucleus model.

## MVP posture

The first relation UI attaches existing visible work to an engagement. Direct Markplane↔Forgejo links follow after both sources are stable. Equivalence, mirroring, and canonical-object selection are explicitly not relation kinds in v0.x.

## Open Questions

- [assumption] Scribe-owned relations are sufficient without writing backlink metadata into Markplane or Forgejo initially.
- Which relation vocabulary belongs in `styrene-work` and which remains Scribe-specific?
- How are relation endpoints presented when the caller can see the relation record but loses access to one endpoint?
- Should endpoint revision drift mark a relation stale, or only update its observation metadata?
- What retention policy applies to dangling relations after source deletion or repository removal?
