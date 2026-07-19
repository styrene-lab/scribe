+++
id = "19da03dc-35e0-4301-95ec-9101e040ee8b"
kind = "design_node"
title = "Workbench API and Realtime Contract"
tags = ["design", "api", "realtime"]

[data]
title = "Workbench API and Realtime Contract"
status = "resolved"
issue_type = "design"
priority = 2
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["d608e746-2624-4f32-ae1a-a35e212bca84", "04709955-b2e6-44b8-9259-be26d692bf91", "c9a29dd4-be77-418f-be0e-775467936605", "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e"]
open_questions = []
+++

## Overview

# Workbench API and Realtime Contract

Define Scribe's reach-back coordination boundary: a versioned HTTP application API for all durable semantics, plus a first-class MCP server that exposes bounded, agent-safe projections and commands over those same application services.

## Scope

- Versioned HTTP API for workspaces, engagements, work queries, repositories, team state, activity, integrations, and commands; this is the canonical machine contract.
- First-class MCP server for Omegon and other authorized agent clients, implemented as a projection/command adapter over the HTTP application contract rather than an independent domain backend.
- Reach-back behavior: Flynt, Omegon, Markplane-aware tooling, and automation call the running Scribe service when shared coordination is needed; Scribe does not mount, crawl, or mutate their local repositories or vaults.
- Cursor pagination, stable filtering/sorting, sparse/expanded representations, and explicit freshness metadata.
- Realtime event stream for snapshot generations, source health, job progress, activity, and command outcomes.
- Authentication envelopes separated by client class: browser session, scoped automation token, and short-lived delegated MCP/agent grant.
- OpenAPI 3.1 contract derived from scenarios before implementation; MCP tool/resource schemas are generated or conformance-tested against the same application DTOs.
- Compatibility/version negotiation for independently released HTTP and MCP clients.
- Bounded agent-facing projections rather than dumping whole workspaces into model context; every list/search tool requires explicit workspace scope and hard result/token ceilings.

The API must not expose SQL rows or provider DTOs as its stable public schema.

## Adversarial Review Findings

- **Finding 1:** Browser sessions, automation tokens, and agent delegation have different threat models and should share domain services, not necessarily one auth envelope.
- **Finding 2:** Realtime must define resumption, gap detection, backpressure, authorization changes, and snapshot rebase behavior.
- **Finding 3:** OpenAPI does not specify event-stream semantics; an AsyncAPI or equivalent event contract may be required.
- **Finding 4:** A generic work query can become an accidental denial-of-service surface without bounded complexity.
- **Finding 5:** An MCP server is a confused-deputy and context-exfiltration boundary: tool discovery must not imply permission, tool output must be workspace-filtered, and agent grants must be narrower than human sessions.
- **Finding 6:** Duplicating business logic in HTTP handlers and MCP tools guarantees semantic and authorization drift; both must invoke the same use-case services and policy checks.
- **Finding 7:** Reach-back makes Scribe availability visible to integrations. Local products must remain useful offline and queue only explicit, reviewable contributions—never silently cache mutation authority.

## Reach-back contract decision

Scribe is the network-reachable coordination authority. Integrations initiate outbound calls to Scribe; Scribe does not require filesystem reach into Flynt, Omegon, or Markplane working copies. Local products retain their own data and continue local work when Scribe is unavailable. Shared engagement lookup, cross-authority relations, attention state, activity publication, and commands happen through Scribe's API or MCP server.

### Contract layers

1. **Application/use-case layer:** owns authorization, workspace scoping, query bounds, idempotency, audit, and command outcomes.
2. **HTTP API:** canonical durable protocol for browser, service, and automation clients. `/api/v1` is described by OpenAPI 3.1; incompatible semantics require a new major path/version.
3. **MCP server:** agent-oriented projection over the same use cases. It may reshape output for context economy but cannot invent broader queries, permissions, or mutations than the HTTP contract.
4. **Realtime stream:** SSE is the initial server-to-client mechanism for source health, projection generations, job progress, and command outcomes. It is advisory invalidation/progress, not the durable source of truth; clients re-read HTTP snapshots after a gap.

### MCP protocol and transport baseline

- Gate 4 pins the Model Context Protocol revision to `2025-06-18` and uses the official `rmcp` crate at exact version `1.7.0`, matching Omegon core's current lockfile. Scribe enables `server`, `macros`, and the Streamable HTTP server transport only; it does not import Omegon's client-side child-process runtime.
- Gate 4 starts with remote Streamable HTTP on the same Scribe origin. It reuses Gateway TLS and Scribe's delegated-grant authentication while keeping MCP routing and rate limits distinct from browser/API paths.
- Scribe uses Axum `0.8.x`, matching Omegon's embedded web control plane, and mounts both `/api/v1` and `/mcp` on one router. HTTP handlers and MCP tools remain thin adapters over a Scribe-owned shared read-use-case/DTO layer.
- Omegon Extension SDK's `mcp_shim` is compatibility evidence for protocol `2025-06-18`, method translation, and generic-client interoperability, but it is not Scribe's server runtime: the shim is stdio-only and extension-process-oriented.
- A local stdio bridge is deferred. If later required by a client, it is a thin separately packaged proxy to the remote MCP endpoint and must not embed Scribe domain logic, hold standing human credentials, or gain local filesystem authority.
- Legacy HTTP+SSE MCP transport is not a required compatibility target. SSE remains Scribe's browser/application invalidation stream, not the MCP transport decision.
- Before implementation, a bounded spike must prove initialize/capability negotiation, authenticated Streamable HTTP, cancellation, pagination, structured tool errors, schema exposure, and reconnect behavior. Failure selects another SDK without changing the application contract.

### Initial MCP affordances

**Resources** provide stable, read-oriented context with explicit freshness and canonical HTTP/deep links:

- workspace summary,
- engagement summary,
- individual work-item summary,
- source/integration health,
- command status and audit correlation.

**Tools** are deliberately bounded:

- list/search work within one workspace with fixed page and response-size ceilings,
- get engagement and work details,
- explain attention reasons and freshness,
- create/remove Scribe-owned engagement relations or annotations when the delegated grant permits,
- submit the same authority-routed command exposed by HTTP only after the mutation gate enables it,
- query command outcome by correlation ID.

MCP prompts are optional convenience templates and are never an authorization or workflow-policy mechanism. The server exposes no arbitrary SQL, provider passthrough, unrestricted workspace dump, filesystem path, shell execution, secret retrieval, or generic HTTP fetch tool.

### Identity and delegation

- Interactive browser calls use Signum-backed Scribe sessions and CSRF protection.
- Automation uses hashed, revocable service tokens scoped to workspace, capabilities, and expiry.
- Remote MCP calls require a short-lived delegated agent grant bound to workspace, service subject, allowed tool/command kinds, optional engagement/repository scope, delegating human, nonce, and expiry.
- Every MCP response is filtered using the effective grant at execution time. Tool listing is capability-aware where protocol support allows, but execution authorization is mandatory regardless.
- Every state-changing call records human delegator, agent/service subject, tool and HTTP operation, arguments digest, target, result, correlation ID, and resulting observation.
- Revocation terminates new calls immediately; long-running operations retain an auditable cancelled or indeterminate outcome rather than completing invisibly.

### Bounded context and injection resistance

Provider titles, bodies, annotations, and agent-authored text are untrusted data. MCP responses use typed fields rather than concatenated instruction prose, identify provenance, omit bodies by default, truncate deterministically, and never place source content into tool descriptions or server instructions. Detail retrieval requires an explicit ID and permission. Pagination and search enforce fixed complexity and response ceilings.

### Reach-back failure semantics

- Scribe unavailable: local applications show coordination unavailable/stale and preserve local work; read caches are marked with observation time.
- Reads may use last-known bounded projections but never present them as current.
- Writes are not blindly retried. A client may retain an explicit local contribution envelope with idempotency key, expected revision, expiry, and human-visible pending state.
- Access revocation discards queued credentials and prevents replay; the contribution remains local until reauthorized or abandoned.
- MCP transport disconnect does not determine command failure. Clients resolve by idempotency/correlation ID through the API after reconnect.

### Realtime retention and resume

- Each workspace retains 10,000 authorized event envelopes or 24 hours, whichever is smaller; operators may lower but not silently raise this without load/privacy review.
- Event IDs are opaque, monotonically increasing per workspace stream and bind workspace, authorization epoch, event schema version, and projection generation.
- A client resumes with `Last-Event-ID`. If the ID is retained and authorization epoch still matches, delivery continues after it with at-least-once semantics; clients deduplicate by event ID.
- If the cursor is unknown, expired, belongs to another workspace, crosses an authorization change, or the server detects a generation gap, the stream emits/returns `rebase_required` with current generation and closes. The client fetches a fresh authorized HTTP snapshot, replaces local projection state, then reconnects from the returned stream cursor.
- Revocation or role/scope reduction increments the authorization epoch and closes affected streams immediately. Retained events are filtered again at delivery time; resume never resurrects prior visibility.
- Slow consumers receive bounded buffers. On overflow the server drops the connection with `rebase_required`; it never grows memory unbounded or skips events while pretending continuity.
- Realtime payloads are compact invalidations/progress/outcome envelopes containing opaque IDs, generations, source health, and canonical fetch links—not work bodies or complete projections.

### Compatibility and redaction

- API major versions have explicit deprecation windows; additive fields are allowed within a major version, while clients ignore unknown fields.
- MCP tools and resources carry schema/version metadata and conformance fixtures derived from the same DTO definitions as HTTP.
- Responses distinguish omitted-by-default, redacted-by-policy, unavailable-at-source, and absent fields; redaction is not represented as null ambiguity.
- PostgreSQL full-text search covers only the bounded normalized metadata approved by the persistence design and is transactionally consistent with the current projection; unbounded body/comment search is absent.

## Resolved decisions

- Coordination is reach-back: integrations call Scribe; Scribe does not become a filesystem-sidecar for local products.
- HTTP `/api/v1` is the canonical machine contract; MCP is a first-class agent adapter over shared use cases, not a second backend.
- Gate 4 begins with remote Streamable HTTP on the Scribe origin; any later stdio support is a stateless proxy, not another server implementation.
- MCP protocol revision `2025-06-18`, official `rmcp` `=1.7.0`, and Axum `0.8.x` are pinned from the current Omegon ecosystem compatibility evidence.
- Browser, automation, and MCP clients use distinct authentication envelopes.
- SSE is the initial advisory realtime transport; each workspace retains at most 10,000 envelopes or 24 hours, and gaps, expiry, authorization changes, or slow-consumer overflow require an authorized HTTP snapshot rebase.
- Agent context is bounded, typed, provenance-marked, and body-minimized by default.
- MCP mutation is absent until Gate 7 and thereafter uses the same authority-routed command path, delegation, idempotency, and audit as HTTP.
- No arbitrary provider passthrough, SQL, filesystem, shell, secret, generic-fetch, or whole-workspace MCP affordance ships.

## Open Questions

None for the v0.x API/MCP/realtime contract. Gate 4 pins MCP `2025-06-18`, `rmcp =1.7.0`, and Axum `0.8.x` from the current Omegon ecosystem.
