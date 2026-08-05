# Scribe Workbench GUI MVP

## Decision

Ship the first useful project-management surface as an embedded, same-origin browser application in the existing `scribe-agent serve` image. Do not wait for a separate Dioxus application or adopt Vikunja as a runtime dependency. Vikunja remains the validated interaction benchmark: fast work discovery, compact list/board affordances, clear state, filters, detail inspection, and low-friction movement through work.

The MVP optimizes one job: **a maintainer opens one workspace, sees what needs attention across repositories, inspects an item, and either opens the authority source or changes its open/closed state.**

## MVP workflow

1. Open `/workbench/<workspace-id>` through the trusted Hub gateway.
2. Review freshness and visible work counts.
3. Search and filter the current work projection by lifecycle.
4. Select an item to inspect body, tags, assignee, authority, and source freshness.
5. Open the canonical provider URL for provider-native operations.
6. For forge-authoritative work, close or reopen the item through Scribe's audited command route.
7. Refresh the projection without leaving the workbench.

## Included affordances

- Responsive shell usable on desktop and tablet.
- Compact attention-oriented work list, not a decorative dashboard.
- Search, lifecycle filter, stale-source warning, and visible counts.
- Selection-preserving detail pane.
- Explicit canonical-source deep link.
- Open/close state command with pending, success, and failure feedback.
- Empty, loading, unavailable, unauthorized, and stale states.
- Keyboard-accessible controls and semantic HTML.
- Same-origin API calls; no browser-visible Scribe identity configuration.

## Deliberate exclusions

- Configurable boards, columns, workflows, or custom fields.
- Drag and drop; state changes use explicit buttons first.
- Task creation, body editing, comments, attachments, assignments, and label mutation.
- Portfolio charts, calendars, Gantt views, notifications, and realtime transport.
- Multi-workspace discovery and administration.
- A separate frontend toolchain, package registry, or independently deployed web image.
- Direct browser trust in `X-Scribe-*` headers. The trusted gateway remains responsible for authentication and header injection until Signum bearer validation lands.

## Acceptance gates

1. The embedded page and assets are served by the canonical HTTP process without filesystem writes or a Node runtime.
2. Real API DTOs drive the UI; no parallel frontend-only work model is introduced.
3. List, detail, canonical-link, stale, empty, and command-result paths render deterministically.
4. User-controlled provider content is inserted with DOM text APIs, never HTML interpolation.
5. External links use `noopener noreferrer`; API paths encode identifiers.
6. Static responses set a restrictive Content Security Policy and anti-sniffing/referrer headers.
7. Rust route tests prove the shell and assets are reachable and preserve the existing API routes.
8. The production container build includes the workbench automatically through compile-time embedding.

## Next increments

After dogfood, measure which missing affordance costs the most time. Likely candidates are repository grouping, saved views, task creation routed to the authority, and a board projection. Dioxus remains an implementation option only when state complexity justifies its build and maintenance cost; it is not required for this MVP.
