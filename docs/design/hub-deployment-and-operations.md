+++
id = "d84e730b-aa1e-42ba-b634-70e3c71afaa7"
kind = "design_node"
title = "Styrene Hub Deployment and Operations"
tags = ["design", "deployment", "styrene-hub", "operations"]

[data]
title = "Styrene Hub Deployment and Operations"
status = "seed"
issue_type = "design"
priority = 3
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["a71d4303-ee03-418e-aa6f-7a39117a6c36", "04709955-b2e6-44b8-9259-be26d692bf91", "19da03dc-35e0-4301-95ec-9101e040ee8b", "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e"]
open_questions = [
  "Which Hub backup target is the first supported off-node copy destination?",
]
+++

## Overview

# Styrene Hub Deployment and Operations

Package Scribe as a supported Forge-face application in the initial Styrene Hub lab nucleus.

## Scope

- Scribe service molecule and Hub compound integration.
- Runtime image, non-root user, persistent volume, configuration, secret injection, and network policy.
- Gateway routing, TLS, Signum OIDC, Forgejo/GitHub webhooks, and internal service discovery.
- SQLite backup/restore and disaster-recovery drills.
- Health/readiness probes, metrics, structured logs, traces, dashboards, and alerts.
- Upgrade, migration, rollback, and compatibility procedure.
- Resource sizing and offline/degraded behavior.
- Dogfood deployment topology on Brutus and release promotion through ArgoCD.
- Future PostgreSQL/external-worker deployment profile without imposing it on the lab nucleus.

Scribe remains a separately bounded application even when Hub is its first deployment home.

## Adversarial Review Findings

- **Finding 1:** SQLite on Kubernetes requires explicit single-writer scheduling, volume semantics, and backup consistency; ‘persistent volume’ is insufficient.
- **Finding 2:** A single pod combining API and jobs complicates zero-downtime upgrades and migrations but is acceptable if downtime is explicitly budgeted.
- **Finding 3:** Container supply-chain controls, SBOM/signing, egress policy, and secret rotation were omitted.
- **Finding 4:** ArgoCD rollback cannot reverse a database migration; application rollback compatibility windows are mandatory.

## v0.x Hub deployment decision

Scribe ships as one OCI image and one-replica Hub workload. The binary serves the browser/API, runs reconciliation/jobs, and owns the single SQLite writer. This accepts planned downtime and process-level failure in exchange for a small, inspectable operating system.

### Workload and storage

- One `Deployment` replica with `Recreate` strategy; never start old and new writers concurrently.
- One ReadWriteOnce `local-path` PVC for `/var/lib/scribe`, matching the existing Hub lab storage pattern.
- Explicit node affinity to the designated Hub node and a disruption budget that documents, rather than pretends away, single-node availability.
- Graceful termination stops intake, drains/leases jobs to a checkpoint, checkpoints WAL, and closes SQLite before the pod exits.
- A migration/maintenance command runs before application startup while no other writer exists.
- Resource requests/limits and load qualification follow the lab-envelope node: 20 people, 50 repositories, 100,000 retained observations, 25,000 current rows.

### Network exposure

- Gateway exposes browser/API under one Scribe origin, using Signum OIDC for interactive authentication.
- Provider webhooks use a separate exact path with body-size limit, method restriction, signature verification, replay/deduplication, and provider-specific rate limit.
- Metrics, readiness, migration, backup, and administrative diagnostics remain cluster-internal or require administrator authentication; they are not exposed through the public webhook listener.
- Egress is allowlisted to configured Forgejo/Signum endpoints, DNS, and explicitly enabled external providers. Scribe has no entitlement or telemetry call home.
- NetworkPolicy permits Gateway ingress, required DNS/identity/forge egress, and backup target access only.

### Secrets

- OIDC client secret, session-signing material, provider credentials, webhook secrets, and backup-encryption key arrive as secret references/files from the Hub secret substrate.
- Secrets are not environment-dumped, stored in SQLite, emitted in diagnostics, included in backups, or rendered to the browser.
- Rotation updates the referenced secret and triggers bounded reload/restart without changing installation authority IDs.

### Health model

- **Liveness:** event loop and internal watchdog respond; does not depend on Forgejo, Signum, internet, or successful reconciliation.
- **Readiness:** schema is compatible, migrations complete, SQLite is writable, keys/config are loaded, and the HTTP server can serve local state. Provider outage does not remove readiness; it degrades source health.
- **Startup:** migration/integrity preflight completes within a bounded timeout.
- Source health, stale age, queue depth, backup age, and audit-chain status are separate application metrics and UI warnings.

### Backup and restore

- Daily SQLite-aware encrypted backup with checksum; immediate backup before every migration or upgrade.
- Copy backups off the Scribe PVC so node/volume loss does not destroy both primary and recovery material.
- Quarterly clean-environment restore drill validates the 24-hour RPO and 30-minute RTO.
- Restore recreates application data and projections but requires provider/identity secrets to be reattached from the secret substrate.
- Backup failure or age beyond 25 hours is an operator alert and blocks non-emergency schema migration.

### Upgrade and rollback

1. Confirm current version/schema compatibility and successful recent backup.
2. Stop the single application writer.
3. Run migration preflight and migration job/command.
4. Start the new image and run smoke checks over local state and one reconciliation.
5. If the schema remains backward-compatible, image rollback is permitted.
6. If migration is one-way, rollback means stop new version, restore pre-migration backup, deploy old version, and reconcile provider state.

ArgoCD desired-state rollback alone is never described as database rollback.

### Supply chain

- Build multi-stage, non-root OCI image with immutable version and source-revision labels.
- Publish immutable semver and source-SHA tags; deployments pin digest.
- Generate SBOM and vulnerability scan in CI; sign release images and verify according to Hub admission capability.
- Image contains no credentials, local config, package-manager cache, shell tooling beyond documented operational need, or dynamic frontend CDN dependency.

### Observability

Emit structured logs, metrics, and traces with correlation IDs. Never use workspace names, repository names, issue titles/bodies, actor emails, tokens, or webhook payloads as metric labels or default log fields. Source IDs and hashed/opaque work IDs are allowed. Retain the 30-day operating evidence required by the scale-trigger node.

## Resolved decisions

- One replica with Recreate strategy and local-path RWO storage is the v0.x production topology.
- Provider outages degrade source health but do not fail liveness/readiness or hide last-known-good work.
- Public webhook ingress is isolated from internal diagnostics and administration.
- Daily encrypted off-PVC backup, pre-migration backup, and quarterly restore drill are mandatory.
- Planned downtime up to fifteen minutes is accepted.
- Rollback is schema-compatibility based or backup-restore based, never merely ArgoCD image rollback.
- Release images are non-root, digest-pinned, SBOM-scanned, and signed where Hub verification supports it.
- No content-derived labels are emitted in operational telemetry.

## Open Questions

- Which Hub backup target is the first supported off-node copy destination?
