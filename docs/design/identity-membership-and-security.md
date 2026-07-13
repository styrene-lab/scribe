+++
id = "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e"
kind = "design_node"
title = "Identity, Membership, Authorization, and Security"
tags = ["design", "security", "signum", "identity"]

[data]
title = "Identity, Membership, Authorization, and Security"
status = "resolved"
issue_type = "design"
priority = 1
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["558e2f46-63d5-4b59-9b00-9090c2325ec4", "d608e746-2624-4f32-ae1a-a35e212bca84"]
open_questions = []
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

## Lab trust model decision

Scribe v0.x operates inside one Hub trust domain. Signum is the only interactive identity provider, Forgejo is the first external authority, and Scribe itself holds workspace membership and role assignments. The deployment is not anonymous, public-signup, or internet-multi-tenant.

### Trust boundaries

1. **Browser ↔ Scribe:** browser session established from Signum OIDC authorization-code flow with mandatory PKCE S256. Scribe uses secure, HTTP-only, SameSite cookies and server-side session records; access tokens are not stored in browser JavaScript.
2. **Scribe ↔ Signum:** OIDC discovery/JWKS and token verification. Signum `sub` is the stable Scribe human identity key. Email, username, and display name are mutable profile attributes.
3. **Scribe ↔ Forgejo:** one installation credential reference supplied through the Hub secret substrate. Provider actors are identified by immutable Forgejo numeric/user subjects when available; they are not automatically Scribe members.
4. **Scribe ↔ storage:** PostgreSQL and encrypted backup bundles contain coordination data, retained provider observations, sessions, and audit evidence. Raw provider credentials and Signum administration tokens are never stored in application tables.
5. **Agent/service boundary:** no Omegon agent command authority in v0.1. Later service identity never inherits a human role through name, email, or identity linking.

### Membership and roles

The lab model has three hierarchical workspace roles:

| Role | Read | Coordinate | Administer |
|---|---|---|---|
| Viewer | View authorized workspace, engagement, source-health, and work projections | No | No |
| Member | Viewer rights plus create/update engagements, annotations, saved views, and later allowed work commands | No installation/membership administration | No |
| Administrator | Member rights plus membership, installation, repository binding, export, backup/restore initiation, and workspace policy | Yes | Yes |

There are no custom roles, repository-scoped Scribe roles, policy language, SCIM groups, or additive permission packs in v0.x. Provider permissions remain independent: a Scribe role cannot grant Forgejo rights. Before a later provider mutation, Scribe checks both workspace permission and current provider capability.

### Bootstrap and break-glass

- The first administrator is configured once by immutable Signum `sub` in deployment configuration or a one-shot bootstrap command; mutable email/username is forbidden.
- After the first administrator is established, bootstrap input is disabled and ordinary membership changes require an existing Scribe administrator.
- If Signum is unavailable, existing unexpired Scribe sessions may continue for a bounded grace period, but new login and sensitive administrative actions are unavailable.
- Break-glass is an offline Hub-console command requiring filesystem/terminal access to the Scribe pod or mounted data volume. It can add or replace one administrator by Signum `sub`, emits a high-severity audit event, and never exposes an HTTP bypass or static bearer token.
- Signum's current static admin-token UI is not reused as Scribe authentication.

### Sessions and revocation

- Scribe sessions are opaque random identifiers stored as hashes server-side.
- Idle timeout: 12 hours. Absolute timeout: 7 days for lab dogfood.
- Logout deletes the server-side session immediately.
- Membership suspension/deletion revokes all Scribe sessions for that subject in the same transaction.
- Role reduction increments a subject authorization generation; requests with older session generation are rejected.
- Signum access/ID tokens are accepted only during OIDC callback and are not treated as long-lived Scribe sessions.
- Signum's future revocation endpoint is not a v0.x dependency. Before exposure beyond lab-only dogfood, Scribe requires one of two verified profiles: OIDC back-channel logout/security-event delivery keyed by issuer+subject+session with retry/replay protection, or token introspection checked on sensitive actions and at most every five minutes for active sessions. If Signum supports neither, external exposure is blocked.
- Any verified disable/logout event revokes all Scribe sessions and read-only MCP grants for the Signum subject and increments the authorization generation. Delivery is idempotent and audited; provider identity links remain historical attribution, not login authority.

### Provider identity linking

No automatic linking uses email or username. A provider identity link requires one of:

- an authenticated provider OAuth flow proving the provider-issued subject,
- administrator confirmation based on provider API subject evidence,
- a signed/provider-originated assertion supported by the adapter.

A link is an explicit, auditable Scribe record and does not transfer provider permissions. Unlinking does not rewrite historical actor provenance.

### Agent delegation

- Agent-initiated commands are excluded from v0.1. Read-only MCP reach-back is included: an operator explicitly grants a service subject bounded workspace/resource access, and all reads remain subject to current membership, source visibility, response ceilings, and audit/correlation logging. The future mutation contract is a short-lived grant created by a human Member/Administrator and containing workspace, agent service subject, allowed command kinds, allowed repository/engagement scope, expiry no longer than one hour, nonce, and delegating human. Every action records both identities. No refresh token, standing administrator grant, or implicit delegation through an Omegon session is permitted.

### Data classification

| Class | Examples | Handling |
|---|---|---|
| Public | Explicitly public repository names/URLs | Normal logs and export, subject to workspace policy |
| Internal | Engagement titles, issue titles, labels, assignments, annotations | Authenticated workspace access; redact from metrics/logs by default |
| Sensitive | Issue bodies, provider payloads, emails, actor links, audit detail, session metadata | Minimize retention; authorized detail/export only; never metric labels |
| Secret | Provider tokens, OIDC client secret, cookie/signing keys, backup encryption keys, break-glass material | Secret substrate only; never PostgreSQL application tables, logs, exports, or API responses |

Only Administrators may export complete workspace or audit data. Members may export a bounded view only after that capability is explicitly designed; it is absent in v0.1.

### Audit threat model

Audit is append-only at the application layer with sequence, correlation ID, actor/delegator, action, target, result, timestamp, and previous-entry hash. This detects accidental or post-hoc row modification but does not defeat a Hub/root administrator controlling the database and application keys. Backups and optional export to an independently controlled append-only destination provide stronger evidence. The UI and documentation must not call the local table tamper-proof.

### Web and integration controls

- CSRF token plus SameSite cookie checks for state-changing browser requests.
- Exact redirect URI and origin allowlists; no wildcard production CORS.
- Strict outbound allowlist to configured Signum and forge endpoints to constrain SSRF.
- Webhook signature verification, bounded bodies, replay/deduplication, and rate limits.
- Structured errors omit internal paths, credentials, provider response bodies, and stack traces.
- Security headers include CSP, HSTS at the Gateway, frame denial, MIME sniff protection, and no-store on authenticated responses.

## Resolved decisions

- Signum `sub` is the canonical human identity; profile claims are mutable aliases.
- Viewer, Member, and Administrator are the only v0.x Scribe roles.
- Scribe authorization never substitutes for provider authorization.
- Break-glass is an audited offline Hub-console action, not an HTTP backdoor.
- Session revocation is server-side and immediate for Scribe membership changes.
- Provider identity links require provider-subject proof and confer no permissions.
- Agent commands are absent in v0.1; future delegation is explicit, scoped, short-lived, and dual-attributed.
- Complete export is Administrator-only.
- Local hash-chained audit is tamper-evident, not tamper-proof against Hub root.
- Lab dogfood may rely on bounded Scribe session expiry and membership checks; external exposure requires verified Signum back-channel logout/security events or introspection with a five-minute maximum active-session check interval.

## Open Questions

None for lab dogfood. External exposure is explicitly gated on a verified Signum revocation profile as specified above.
