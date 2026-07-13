+++
id = "0d729b36-b159-4d6d-95a9-17ec461b94f2"
kind = "design_node"
title = "Program Sequencing and First Vertical Slice"
tags = ["design", "roadmap", "delivery", "vertical-slice"]

[data]
title = "Program Sequencing and First Vertical Slice"
status = "exploring"
issue_type = "design"
priority = 0
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = []
open_questions = []
+++

## Overview

# Program Sequencing and First Vertical Slice

Convert the design program into an evidence-driven delivery sequence with explicit gates, dependencies, compatibility windows, and rollback points.

## Required plan

- Define the first dogfood workflow and measurable success criteria.
- Inventory current consumers and decide whether migration or clean break is justified.
- Separate upstream `styrene-work` changes from Scribe-local implementation.
- Deliver one read-only end-to-end slice before introducing remote mutation or bidirectional synchronization.
- Establish milestones for domain/storage, provider observation, API, UI, commands, Hub deployment, and integration clients.
- Define exit criteria and explicit deferred scope for every milestone.
- Track cross-repository changes and compatibility matrices.

## Adversarial Review Findings

- **Finding 1:** The original program had no critical path; all architecture nodes could progress independently and create incompatible assumptions.
- **Finding 2:** Attempting provider breadth, team domain, realtime API, UI, mutation, and Hub deployment concurrently would maximize rework.
- **Finding 3:** Bidirectional mirroring should not be on the MVP critical path unless dogfood proves link-only federation insufficient.
- **Finding 4:** A read-only vertical slice is necessary but insufficient as the final milestone; one guarded mutation must eventually prove authority routing.

## Open Questions

- [assumption] The first vertical slice should be Forgejo-first and read-only.
- Which real Styrene initiative and repositories will serve as the dogfood fixture?
- What current Scribe installation data must survive the first incompatible release?
- Which upstream `styrene-work` contract changes block the slice and which can follow it?
- What release gate authorizes enabling provider mutations?
- What is explicitly excluded from v0.1 Workbench?

