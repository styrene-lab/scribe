+++
title = "Forge Provider Adapter Architecture"
tags = ["design","providers","github","forgejo"]
+++

+++
id = "56333c93-ec63-45c1-82ee-efda08881e59"
kind = "design_node"

[data]
title = "Forge Provider Adapter Architecture"
status = "seed"
issue_type = "design"
priority = 2
parent = "scribe-forge-workbench"
dependencies = []
open_questions = []
+++

## Overview

# Forge Provider Adapter Architecture

# Forge Provider Adapter Architecture

Refactor the current GitHub and Forgejo issue clients into provider adapters that can support the workbench without leaking provider DTOs into the domain.

## Scope

- Provider capabilities and discovery.
- Repository, issue, pull request, review, check/build, release, label, milestone, team, and webhook APIs.
- Provider-native lifecycle and revision preservation.
- GitHub App installation support and Forgejo OAuth/service identity.
- Cursor pagination, conditional requests, rate limits, retries, and backoff.
- Webhook signature verification, replay protection, deduplication, and reconciliation.
- Deterministic normalization into `styrene-work` observations.
- Source-specific mutation handlers with typed conflicts.
- Contract tests and recorded fixtures shared across adapters.

Retain sound HTTP, pagination, HTTPS, and credential protections from current clients; rewrite the narrow `ForgeIssue`-centric abstraction where it blocks richer provider capabilities.

## Open Questions
