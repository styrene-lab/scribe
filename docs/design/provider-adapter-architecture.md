+++
id = "56333c93-ec63-45c1-82ee-efda08881e59"
kind = "design_node"
title = "Forge Provider Adapter Architecture"
tags = ["design", "providers", "github", "forgejo"]

[data]
title = "Forge Provider Adapter Architecture"
status = "seed"
issue_type = "design"
priority = 2
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["ffc9b33a-5402-46ad-9525-a7a8ee1e0bff", "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e"]
open_questions = [
  "[assumption] Forgejo and GitHub are the only providers needed for the first stable adapter contract.",
  "Which provider objects are MVP-critical, and which should remain deep links until later?",
  "How is adapter capability discovery versioned per installation and repository?",
  "What is the fixture sanitization policy for recorded provider responses?",
  "How are renamed/transferred/deleted repositories and users represented?",
  "Where is GraphQL justified versus REST for GitHub?"
]
+++

## Overview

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

## Adversarial Review Findings

- **Finding 1:** The proposed surface is too broad for one refactor; issue, PR/review, and check/release capabilities need staged adapter contracts.
- **Finding 2:** Webhooks are hints, not truth; every adapter requires periodic authoritative reconciliation and deletion/tombstone discovery.
- **Finding 3:** Provider permission drift, installation suspension, repository transfer, and API version drift were omitted.
- **Finding 4:** Recorded fixtures can contain private source content and credentials and require sanitization and access policy.

## Open Questions

- [assumption] Forgejo and GitHub are the only providers needed for the first stable adapter contract.
- Which provider objects are MVP-critical, and which should remain deep links until later?
- How is adapter capability discovery versioned per installation and repository?
- What is the fixture sanitization policy for recorded provider responses?
- How are renamed/transferred/deleted repositories and users represented?
- Where is GraphQL justified versus REST for GitHub?
