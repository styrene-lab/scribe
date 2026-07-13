+++
id = "38a451a8-34b3-4891-a277-4f6b1ab735ac"
kind = "design_node"
title = "Legacy Migration and Repository Refactor"
tags = ["design", "migration", "refactor", "rewrite"]

[data]
title = "Legacy Migration and Repository Refactor"
status = "exploring"
issue_type = "design"
priority = 1
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["558e2f46-63d5-4b59-9b00-9090c2325ec4", "ffc9b33a-5402-46ad-9525-a7a8ee1e0bff", "d608e746-2624-4f32-ae1a-a35e212bca84"]
open_questions = [
  "[assumption] Existing Scribe installations contain user state worth migrating rather than resetting during pre-1.0 development.",
  "Which current APIs, tools, config files, and databases have external consumers in practice?",
  "What evidence determines keep, refactor, rewrite, or delete for each module?",
  "Can the old and new schema safely coexist in one binary during migration?",
  "What is the deprecation date and removal criterion for Codex compatibility?",
  "Should the current repository history be evolved in place or should new crates begin beside a frozen legacy adapter?"
]
+++

## Overview

# Legacy Migration and Repository Refactor

Plan an incremental transformation that preserves useful code while retiring architecture tied to Scribe's former sync-engine role.

## Inventory decisions

- Keep/refactor: GitHub and Forgejo HTTP clients, OAuth device flow, token store, credential helper, engagement stable IDs, SQLite migration machinery, typed errors, security protections, and Omegon extension packaging.
- Rewrite: forge issue-only shared contract, issue↔task mapping center, request-driven runtime, configuration-only engagements, and sync database schema.
- Isolate/deprecate: Codex task model dependency, task-file mapper, vault bridge, mtime conflict algorithm, and default `codex` feature.
- Recast: `scribe-agent` as a client of the Scribe application API plus optional local/embedded mode.
- Resolve naming collision between the `styrene-forge` crate and the Styrene Forge product.

## Migration requirements

- Data migration for existing issue maps and work logs.
- Config migration with dry-run and backup.
- Compatibility window for current seven agent tools.
- Feature flags only where they enable staged removal; no permanent dual architecture.
- Repository docs, examples, manifests, CI, packaging, and public metadata updated with each milestone.
- Remove dead compatibility code after migration evidence is complete.

## Adversarial Review Findings

- **Finding 1:** The keep/rewrite list was asserted before a module-by-module dependency, test, and consumer audit.
- **Finding 2:** Maintaining seven old tools while replacing their backing semantics risks accidental permanent dual architecture.
- **Finding 3:** Pre-consumer status may make clean breaks cheaper than migration; migration cost must be justified by observed installations.
- **Finding 4:** The path dependency on sibling Codex is an immediate build/release liability and should be removed from the default graph early.

## Open Questions

- [assumption] Existing Scribe installations contain user state worth migrating rather than resetting during pre-1.0 development.
- Which current APIs, tools, config files, and databases have external consumers in practice?
- What evidence determines keep, refactor, rewrite, or delete for each module?
- Can the old and new schema safely coexist in one binary during migration?
- What is the deprecation date and removal criterion for Codex compatibility?
- Should the current repository history be evolved in place or should new crates begin beside a frozen legacy adapter?
