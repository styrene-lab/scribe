+++
title = "Mirroring and External Forge Strategy"
tags = ["design","mirroring","integration"]
+++

+++
id = "2a95d28f-1481-4856-ba31-544f92175f71"
kind = "design_node"

[data]
title = "Mirroring and External Forge Strategy"
status = "seed"
issue_type = "design"
priority = 2
parent = "scribe-forge-workbench"
dependencies = []
open_questions = []
+++

## Overview

# Mirroring and External Forge Strategy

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

## Open Questions
