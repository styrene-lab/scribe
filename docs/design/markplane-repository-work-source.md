+++
id = "92ec7797-8cb8-456d-954a-8972d4521b7b"
kind = "design_node"
title = "Markplane Repository Work Source"
tags = ["design", "markplane", "repository", "adapter"]

[data]
title = "Markplane Repository Work Source"
status = "exploring"
issue_type = "design"
priority = 2
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = []
open_questions = [
  "[assumption] Markplane's documented file format will remain stable enough for a compatibility adapter.",
  "How does Scribe discover the canonical default branch and repository revision for local versus Forgejo-hosted clones?",
  "What is the precise tombstone rule when an item disappears from one Git revision?",
  "Should Markplane epics relate to Scribe engagements automatically by configuration, or only through explicit operator action?",
  "Which custom workflow metadata must remain in a typed facet rather than neutral core?",
  "What deep-link contract works when Markplane's local UI is not reachable from the browser running Scribe?",
]
+++

## Overview

# Markplane Repository Work Source

Integrate Markplane as Scribe's repository-local planning authority after the Forgejo read slice is operating on Hub.

## Boundary

Markplane owns tasks, epics, plans, notes, workflow state, dependency declarations, and generated agent context stored under `.markplane/`. Scribe observes selected default-branch artifacts, projects them through `styrene-work`, and relates them to engagements and forge objects. Scribe does not copy those items into a central generic task table or rewrite Markplane files in the first integration.

## First scope

- Read `.markplane/config.yaml` and canonical item Markdown/YAML from the configured default branch.
- Ignore generated `.context/` and `INDEX.md` as truth; they are derived and may be used only as diagnostics.
- Project tasks and epics first; plans and notes follow only when an active workflow needs them.
- Preserve Markplane ID, repository identity, Git blob revision, path, native status, priority, tags, assignees, and dependency links.
- Normalize configurable task statuses through Markplane's status categories while retaining the native status.
- Represent archived/deleted/renamed artifacts without treating temporary Git or access failure as deletion.
- Reconcile repository content idempotently and publish source freshness independently from Forgejo.
- Deep-link to repository paths or the local Markplane UI where a resolvable endpoint exists.

## Mutation posture

The first adapter is read-only. Later mutation must use expected Git blob revision and produce a commit through an operator-approved repository workflow. Scribe must never overwrite a working tree or silently resolve a Git conflict.

## Compatibility posture

The durable contract is Markplane's documented file format, stable IDs, and Git history—not its internal Rust crates or MCP server. Maintain versioned fixture repositories covering custom workflows, dependencies, archives, malformed items, path changes, and concurrent revisions. Pin Markplane releases for Hub/developer distribution and preserve an independent parser/adapter exit path under its Apache-2.0 license.

## Open Questions

- [assumption] Markplane's documented file format will remain stable enough for a compatibility adapter.
- How does Scribe discover the canonical default branch and repository revision for local versus Forgejo-hosted clones?
- What is the precise tombstone rule when an item disappears from one Git revision?
- Should Markplane epics relate to Scribe engagements automatically by configuration, or only through explicit operator action?
- Which custom workflow metadata must remain in a typed facet rather than neutral core?
- What deep-link contract works when Markplane's local UI is not reachable from the browser running Scribe?
