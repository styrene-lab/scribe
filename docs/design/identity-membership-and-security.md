+++
id = "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e"
kind = "design_node"
title = "Identity, Membership, Authorization, and Security"
tags = ["design", "security", "signum", "identity"]

[data]
title = "Identity, Membership, Authorization, and Security"
status = "exploring"
issue_type = "design"
priority = 1
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["558e2f46-63d5-4b59-9b00-9090c2325ec4", "d608e746-2624-4f32-ae1a-a35e212bca84"]
open_questions = [
  "[assumption] Signum is sufficiently available and stable to be the first production identity provider.",
  "What is the break-glass login and recovery path when Signum or the Hub is unavailable?",
  "Are workspace roles additive, hierarchical, repository-scoped, or policy-derived?",
  "How are provider identities linked without account-takeover through mutable email or username claims?",
  "What exact delegated authority may an Omegon agent receive, from whom, and for how long?",
  "What data is classified as sensitive and who may export it?",
  "How are membership revocation and session/token invalidation propagated?"
]
+++

## Overview

# Identity, Membership, Authorization, and Security

Define the trust model for a distributed-team workbench connected to source-code and automation systems.

## Scope

- Signum/OIDC browser authentication and Forgejo identity linkage.
- Workspace membership and minimal roles for the first deployment.
- Mapping among Styrene identities, provider users, service accounts, bots, and Omegon agents.
- Session security, CSRF, secure cookies, PKCE, logout, and key rotation.
- Secret references and integration with the Styrene secret substrate.
- Least-privilege provider installations and scoped service credentials.
- Authorization for reads, commands, administration, and agent actions.
- Immutable audit events, sensitive-field redaction, and export.
- Webhook and API abuse controls; SSRF, path traversal, injection, and confused-deputy defenses.
- Threat model and security test suite before external exposure.

Enterprise IAM features are deferred, but the initial identity and authorization seams must not prevent later workspace isolation.

## Adversarial Review Findings

- **Finding 1:** The node mixed authentication, authorization, provider credentials, webhook security, and application threats without identifying trust boundaries.
- **Finding 2:** OIDC login does not prove control of a GitHub/Forgejo identity; linking requires provider-verified subject identifiers.
- **Finding 3:** Single-team deployment still needs tenant/workspace scoping to avoid irreversible schema assumptions.
- **Finding 4:** Agent identity and delegated authority are a critical differentiator and attack surface, not a later add-on.
- **Finding 5:** Audit immutability needs a threat model: an administrator controlling the database can rewrite an ordinary audit table.

## Open Questions

- [assumption] Signum is sufficiently available and stable to be the first production identity provider.
- What is the break-glass login and recovery path when Signum or the Hub is unavailable?
- Are workspace roles additive, hierarchical, repository-scoped, or policy-derived?
- How are provider identities linked without account-takeover through mutable email or username claims?
- What exact delegated authority may an Omegon agent receive, from whom, and for how long?
- What data is classified as sensitive and who may export it?
- How are membership revocation and session/token invalidation propagated?
