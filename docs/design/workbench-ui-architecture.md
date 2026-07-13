+++
id = "e425a35c-a7c5-4a7f-8e2e-2cf4e905a35a"
kind = "design_node"
title = "Styrene Forge Workbench UI Architecture"
tags = ["design", "ui", "dioxus", "workbench"]

[data]
title = "Styrene Forge Workbench UI Architecture"
status = "resolved"
issue_type = "design"
priority = 3
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["558e2f46-63d5-4b59-9b00-9090c2325ec4", "19da03dc-35e0-4301-95ec-9101e040ee8b", "5f78db97-e768-4c53-89e2-7911790602b8"]
open_questions = []
+++

## Overview

# Styrene Forge Workbench UI Architecture

Build a responsive browser workbench over the application API, optimized for team attention and cross-repository traceability.

## Initial surfaces

- Attention dashboard.
- Engagement list and detail.
- Unified work table with saved views; board/grouped views after table semantics stabilize.
- Repository and integration health.
- Team assignments and review load.
- Activity and delivery trace.

## Architecture concerns

- Choose Dioxus web/full-stack versus a separate web client based on deployment, accessibility, testing, and team velocity—not ecosystem fashion.
- Shared semantic projections with API and agent tools.
- Visible authority, source, native state, writable capabilities, revision/freshness, stale warnings, and partial failure.
- Optimistic commands with explicit pending/conflict states.
- Responsive layout, keyboard navigation, accessibility, localization readiness, and durable URLs.
- Component and end-to-end test strategy.

The UI should integrate provider-native deep links rather than cloning every Forgejo screen.

## Adversarial Review Findings

- **Finding 1:** Framework selection is premature until rendering mode, deployment, auth, accessibility, and hiring/maintenance constraints are measured.
- **Finding 2:** The surface list lacks onboarding, installation setup, workspace administration, notifications, global search, and conflict resolution.
- **Finding 3:** A unified table must not erase provider-native semantics; cells need source-aware rendering and disclosure.
- **Finding 4:** Optimistic UI is unsafe for indeterminate remote commands unless pending state survives reload and reconciliation.

## UI implementation decision

Use a Dioxus web client compiled into and served by the Scribe application for v0.x. This is a bounded delivery choice, not a claim that Dioxus is categorically superior: the repository and team are Rust-first, the browser client can share generated contract types and one release artifact, and the first slice has a small interaction surface. The UI must use only the public HTTP/SSE contract; server-only domain/store types never leak into components.

Before Gate 5 implementation, a two-day spike must prove Signum callback/session handling, route hydration/direct navigation, accessible table and dialogs, Playwright automation, production asset embedding/CSP, and acceptable debug/release build time. Failure to meet those checks selects a conventional TypeScript client without changing any product or API contract.

### First complete workflow

The Gate 5 workflow is:

1. Administrator signs in through Signum and completes first-admin bootstrap when required.
2. Administrator opens **Integrations**, configures one Forgejo installation by secret reference, tests it, and binds `scribe`, `styrene-work`, and `styrene-hub`.
3. Administrator opens **Engagements**, creates/selects **Scribe Workbench MVP**, and attaches the three visible repository sources.
4. Reconciliation progress appears without blocking navigation.
5. Maintainer lands on **Attention**, sees bounded deterministic reasons and source freshness, filters to the engagement, and opens its detail.
6. Engagement detail shows repository health and current issues with authority/native state/revision; selecting an issue opens an in-workbench detail drawer/page and offers the native Forgejo link.
7. If Forgejo is unavailable, the same path shows last-known-good work plus prominent stale/source warnings rather than an empty success state.

Required screens/routes are sign-in/callback, bootstrap, integration list/setup/detail, engagement list/create/detail, attention, unified work detail, and minimal workspace administration for members plus MCP grants. Broad team analytics, notifications, board view, and global command palette follow the slice.

### URL and navigation contract

Canonical routes use opaque Scribe IDs:

- `/w/{workspace_id}/attention`
- `/w/{workspace_id}/engagements`
- `/w/{workspace_id}/engagements/{engagement_id}`
- `/w/{workspace_id}/work/{work_id}`
- `/w/{workspace_id}/integrations/{installation_id}`
- `/w/{workspace_id}/admin/{section}`

Shareable query state is limited to versioned allowlisted filters: engagement/source/repository IDs, native state/category, attention reason, assignee actor ID, sort key/direction, and opaque page cursor. Search text is URL-addressable only through a short normalized query with no secrets or work bodies. Ephemeral drawers, pending edits, confirmation state, session/grant tokens, CSRF values, and expanded sensitive bodies never enter URLs. Unauthorized or unknown IDs return a non-disclosing not-found surface.

### Revocation, deletion, and stale behavior

- **Source stale/unavailable:** retain last-known-good rows, mark observation age and reason at page and row level, disable commands whose authorization/freshness prerequisite is unknown, and keep native links when still allowed.
- **Endpoint tombstoned:** detail becomes a tombstone view with last-known provenance and relation impact; it is excluded from default current lists but remains reachable through audit/activity where authorized.
- **Access revoked:** remove protected content from client caches immediately after `403`, authorization-epoch SSE close, or snapshot rebase. Replace the current page with a generic “no longer available” surface and safe parent navigation; do not retain titles/snippets in toasts, history state, or persisted browser storage.
- **Provider result absent but not confirmed deleted:** show unavailable/unknown, never deleted.
- Browser storage contains only presentation preferences and opaque navigation IDs. It is not an offline work cache.

### Supported browsers and responsive baseline

Gate 5 supports the current and previous major releases at release qualification time for Chromium, Firefox, and Safari/WebKit. Playwright runs Chromium, Firefox, and WebKit lanes; the production target includes desktop Safari rather than treating WebKit emulation as the only evidence.

- Full workbench: 1024 CSS pixels wide and above.
- Compact supported layout: 768–1023 CSS pixels, with navigation collapsed and tables using priority columns plus explicit detail access.
- Below 768 pixels: sign-in, attention triage, engagement/work detail, health, native deep links, and approval/revocation remain usable; dense administration and bulk/table configuration may show an explicit “larger viewport required” boundary rather than a broken layout.
- Keyboard-only operation, visible focus, skip navigation, semantic landmarks/headings, 200% zoom/reflow for supported workflows, reduced motion, and WCAG 2.2 AA contrast/name-role-value checks are release-blocking.

### Commands, confirmation, and recovery

v0.1 provider coordination is read-only. Scribe-owned create/edit operations use server-confirmed state and expected revision; optimistic presentation may show a durable pending command ID but never fabricate provider success.

- Destructive actions require a dialog naming authority, target, consequence, and recovery semantics. Removing an installation/repository binding, purging data, restoring backup, revoking membership/grants, and deleting an engagement require reauthentication or typed confirmation when impact exceeds one bounded object.
- Cross-authority actions show source and destination authorities, delegated human/service identity, expected revision, and whether the operation changes only a Scribe relation or the native provider.
- Undo is offered only for a real compensating Scribe operation within an advertised window. Provider mutations are never labelled undoable unless the provider command contract defines and verifies a compensating command.
- Timeout/disconnect leaves a visible pending/indeterminate record keyed by correlation ID; the UI queries command status and must not blindly repeat.
- Conflicts preserve the operator's proposed values locally in the page session, display current authoritative state, and require explicit rebase/retry.

### Client architecture and state

- Generated/validated API DTOs form the client boundary; HTTP responses, SSE invalidations, and MCP affordances conform to the same schemas.
- Server state is keyed by workspace plus resource ID and projection generation. SSE invalidates/refetches; it does not patch arbitrary domain state into components.
- Authorization-epoch change clears affected caches and routes through snapshot rebase.
- Components render explicit loading, empty, partial, stale, forbidden/not-found, conflict, pending, and indeterminate states.
- No third-party CDN or runtime asset dependency ships; assets are digestable, CSP-compatible, and embedded or served by Scribe.

## Resolved decisions

- Dioxus web is the v0.x client choice subject to a short Gate 5 viability spike; API isolation permits switching without redesign.
- The first full workflow is Signum/bootstrap → Forgejo integration → engagement → Attention → engagement/work detail → native Forgejo.
- Opaque workspace/engagement/work/integration URLs and allowlisted filters are shareable; secrets, body content, and transient edit state are not.
- Revocation purges client-visible protected content; stale sources retain visibly aged last-known-good state; unknown is never rendered as deleted.
- Current/previous Chromium, Firefox, and Safari are supported; 768 px is the compact full-workbench floor and critical triage remains usable below it.
- Accessibility and browser E2E gates are release-blocking.
- Destructive and cross-authority actions disclose authority/consequence and use only honest compensating undo; indeterminate commands survive navigation by correlation ID.

## Open Questions

None for the Gate 5 UI contract. Reopen only when the framework spike or usability/accessibility evidence invalidates a decision.
