+++
id = "d84e730b-aa1e-42ba-b634-70e3c71afaa7"
kind = "design_node"
title = "Styrene Hub Deployment and Operations"
tags = ["design", "deployment", "styrene-hub", "operations"]

[data]
title = "Styrene Hub Deployment and Operations"
status = "resolved"
issue_type = "design"
priority = 3
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["a71d4303-ee03-418e-aa6f-7a39117a6c36", "04709955-b2e6-44b8-9259-be26d692bf91", "19da03dc-35e0-4301-95ec-9101e040ee8b", "3d380a3e-ab56-46d2-a2a9-c34f0e61f13e"]
open_questions = []
+++

## Overview

# Styrene Hub Deployment and Operations

Package Scribe as a supported Forge-face application in the initial Styrene Hub lab nucleus.

## Scope

- Scribe service molecule and Hub compound integration.
- Runtime image, non-root user, persistent volume, configuration, secret injection, and network policy.
- Gateway routing, TLS, Signum OIDC, Forgejo/GitHub webhooks, and internal service discovery.
- PostgreSQL deployment, backup/restore, and disaster-recovery drills.
- Health/readiness probes, metrics, structured logs, traces, dashboards, and alerts.
- Upgrade, migration, rollback, and compatibility procedure.
- Resource sizing and offline/degraded behavior.
- Dogfood deployment topology on Brutus and release promotion through ArgoCD.
- Preserve one small PostgreSQL primary as the lab profile; add a standby or external workers only after measured need.

Scribe remains a separately bounded application even when Hub is its first deployment home.

## Adversarial Review Findings

- **Finding 1:** PostgreSQL on a one-node lab still requires explicit primary ownership, volume semantics, connection limits, backup consistency, and recovery drills; choosing PostgreSQL does not create HA.
- **Finding 2:** A single pod combining API and jobs complicates zero-downtime upgrades and migrations but is acceptable if downtime is explicitly budgeted.
- **Finding 3:** Container supply-chain controls, SBOM/signing, egress policy, and secret rotation were omitted.
- **Finding 4:** ArgoCD rollback cannot reverse a database migration; application rollback compatibility windows are mandatory.

## v0.x Hub deployment decision

Scribe ships as one application OCI image and one-replica Hub workload beside one small PostgreSQL primary. The application binary serves the browser/API and runs reconciliation/jobs in-process. This accepts planned downtime and process/node-level failure while avoiding a later migration of long-lived authoritative data. Recovery uses removable-media export/import into a clean database.

### Workload and storage

- One Scribe `Deployment` replica with `Recreate` strategy for v0.x.
- One PostgreSQL primary (`StatefulSet` or operator-managed single instance) with a ReadWriteOnce `local-path` PVC, pinned to the designated Hub node. No standby, read replica, distributed database, or HA claim.
- PostgreSQL owns `/var/lib/postgresql/data`; Scribe stores no authoritative database file on its own filesystem.
- Explicit node affinity and disruption policy document the single-node failure domain rather than hiding it.
- Graceful Scribe termination stops intake and releases/checkpoints leased jobs before exit. PostgreSQL receives its own bounded graceful shutdown and recovery checks.
- A controlled migration job uses a dedicated migrator role and advisory lock before the new application version becomes ready.
- Application pool size and PostgreSQL resource limits are bounded against the lab envelope: 20 people, 50 repositories, 100,000 retained observations, and 25,000 current rows.

### Network exposure

- Gateway exposes browser/API under one Scribe origin, using Signum OIDC for interactive authentication.
- Provider webhooks use a separate exact path with body-size limit, method restriction, signature verification, replay/deduplication, and provider-specific rate limit.
- Metrics, readiness, migration, backup, and administrative diagnostics remain cluster-internal or require administrator authentication; they are not exposed through the public webhook listener.
- PostgreSQL is cluster-internal only. Scribe uses a least-privilege runtime role; schema migration uses a separate short-lived role available only to the controlled migration job.
- Egress is allowlisted to configured Forgejo/Signum endpoints, DNS, and explicitly enabled external providers. Scribe has no entitlement or telemetry call home.
- NetworkPolicy permits Gateway ingress, required DNS/identity/forge egress, and backup target access only.

### Secrets

- OIDC client secret, session-signing material, provider credentials, webhook secrets, and backup-encryption key arrive as secret references/files from the Hub secret substrate.
- Secrets are not environment-dumped, persisted in application tables, emitted in diagnostics, included in backups, or rendered to the browser.
- Rotation updates the referenced secret and triggers bounded reload/restart without changing installation authority IDs.

### Health model

- **Liveness:** event loop and internal watchdog respond; does not depend on Forgejo, Signum, internet, or successful reconciliation.
- **Readiness:** schema is compatible, migrations complete, the PostgreSQL primary accepts a bounded application query, keys/config are loaded, and the HTTP server can serve local state. Provider outage does not remove readiness; it degrades source health.
- **Startup:** migration/integrity preflight completes within a bounded timeout.
- Source health, stale age, queue depth, backup age, and audit-chain status are separate application metrics and UI warnings.

### Backup, removable export, and restore contract

- Daily encrypted `pg_dump` custom-format logical backup, with manifest, schema/application version, SHA-256 checksum, row-count summary, and a stable Scribe export/import command contract.
- Immediate logical backup before every schema migration or application upgrade that changes persisted state.
- The first supported off-node target is operator-attached removable media mounted read-write on the Hub host; Scribe must not require cloud, NFS, or another always-on service to complete a recoverable backup.
- Export is atomic from the operator's perspective: write a temporary bundle on the removable target, fsync file and directory, verify checksum plus `pg_restore --list`, then rename to its final immutable name. Never report success for a merely copied or partially written bundle.
- Export uses an operator-approved ext4 removable filesystem labeled `SCRIBE_BACKUP_<installation-id>`; direct FAT/exFAT targets are rejected in v0.x because they do not provide the required ownership, permission, fsync, and atomic-rename semantics.
- The removable bundle excludes PostgreSQL credentials, OIDC secrets, provider tokens, webhook secrets, and backup keys. Encryption key custody is separate from the media.
- Import/restore is an explicit maintenance operation into an empty or disposable database, verifies manifest/checksum/version compatibility before mutation, runs PostgreSQL restore, applies supported forward migrations, and performs domain integrity checks before readiness.
- Quarterly restore drill targets a clean PostgreSQL instance and proves authenticate → view work → mutate work → append audit → reconcile. The first drill must meet 30 minutes; after three consecutive successful drills the release gate tightens to 15 minutes.
- Retention starts with 14 daily and 8 weekly bundles when media capacity permits; low-space conditions fail closed before corrupting an older known-good bundle.
- Remote object storage, NFS, and secondary-node replication are follow-on sinks for the same validated bundle format. They do not define v0.x recoverability.
- Backup failure or age beyond 25 hours is an operator alert and blocks non-emergency schema migration.

### Upgrade and rollback

1. Confirm current version/schema compatibility and a recent verified removable-media backup.
2. Put Scribe into maintenance mode and drain in-process work; leave the PostgreSQL primary available to the migration job.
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

- One Scribe replica plus one small PostgreSQL primary with local-path RWO storage is the v0.x production topology; this is a single-node recovery design, not HA.
- The first off-node backup target is removable ext4 media labeled `SCRIBE_BACKUP_<installation-id>`. Remote/NFS/object-storage sinks reuse the proven export bundle later.
- Provider outages degrade source health but do not fail liveness/readiness or hide last-known-good work.
- Public webhook ingress is isolated from internal diagnostics and administration.
- Daily encrypted removable-media backup, pre-migration backup, and quarterly restore drill are mandatory.
- Planned downtime up to fifteen minutes is accepted.
- Rollback is schema-compatibility based or backup-restore based, never merely ArgoCD image rollback.
- Release images are non-root, digest-pinned, SBOM-scanned, and signed where Hub verification supports it.
- No content-derived labels are emitted in operational telemetry.

## Open Questions

None for the v0.x Hub deployment. Reopen when measured recovery, availability, or scaling requirements exceed this topology.
