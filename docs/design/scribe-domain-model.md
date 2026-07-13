+++
title = "Scribe Team Domain Model"
tags = ["design","domain","workspace","engagement"]
+++

+++
id = "d608e746-2624-4f32-ae1a-a35e212bca84"
kind = "design_node"

[data]
title = "Scribe Team Domain Model"
status = "exploring"
issue_type = "design"
priority = 1
parent = "scribe-forge-workbench"
dependencies = []
open_questions = []
+++

## Overview

# Scribe Team Domain Model

# Scribe Team Domain Model

Define the application-owned objects that turn neutral work observations into a useful team workbench.

## Candidate aggregates

- Workspace and membership.
- Provider installation and repository binding.
- Engagement/initiative and its goals, status, repository scope, owners, and time horizon.
- Cross-source relation and annotation.
- Saved view, filter, grouping, and attention policy.
- Team activity entry and human-authored status summary.
- Notification preference and delivery state.

## Rules

Scribe owns coordination metadata, not provider-owned issue/PR truth. Provider identifiers and revisions must remain intact. Engagements should evolve from the current configuration structs into persisted aggregates without losing stable IDs. Domain types must not depend on GitHub/Forgejo DTOs, UI view models, SQL rows, or the obsolete Codex task model.

## Open Questions
