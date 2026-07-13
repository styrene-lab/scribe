+++
title = "Identity, Membership, Authorization, and Security"
tags = ["design","security","signum","identity"]
+++

+++
id = "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e"
kind = "design_node"

[data]
title = "Identity, Membership, Authorization, and Security"
status = "exploring"
issue_type = "design"
priority = 1
parent = "scribe-forge-workbench"
dependencies = []
open_questions = []
+++

## Overview

# Identity, Membership, Authorization, and Security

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

## Open Questions
