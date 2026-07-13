+++
title = "Legacy Migration and Repository Refactor"
tags = ["design","migration","refactor","rewrite"]
+++

+++
id = "38a451a8-34b3-4891-a277-4f6b1ab735ac"
kind = "design_node"

[data]
title = "Legacy Migration and Repository Refactor"
status = "exploring"
issue_type = "design"
priority = 1
parent = "scribe-forge-workbench"
dependencies = []
open_questions = []
+++

## Overview

# Legacy Migration and Repository Refactor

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

## Open Questions
