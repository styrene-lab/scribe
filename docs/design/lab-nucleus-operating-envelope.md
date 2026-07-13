+++
id = "8a0b7b45-5a0e-470c-a8e2-3ecd8b02ae02"
kind = "design_node"
title = "Lab Nucleus Operating Envelope and Scale Triggers"
tags = ["design", "scale", "lab", "operations"]

[data]
title = "Lab Nucleus Operating Envelope and Scale Triggers"
status = "exploring"
issue_type = "design"
priority = 1
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = []
open_questions = []
+++

## Overview

# Lab Nucleus Operating Envelope and Scale Triggers

Define Scribe's intended v0.x production envelope and the measured conditions that justify—not merely permit—moving toward enterprise or distributed architecture.

## Intended envelope

- One Styrene Hub deployment
- One Scribe workspace and administrative trust domain
- Approximately 2–20 active people
- Tens of bound repositories, not thousands
- Forgejo as primary forge with optional later external observations
- Repository-local Markplane planning
- One Scribe application process and one small PostgreSQL primary
- Background reconciliation in-process
- Planned maintenance windows are acceptable
- Hub-local PostgreSQL data plus removable-media recovery
- Internet may be absent; local operation continues with last-known-good external observations

These numbers are design targets, not contractual hard limits. Tests should exercise the upper end with margin.

## Explicitly shirked enterprise scope

- Hosted multi-tenant control plane
- Billing, subscriptions, plans, quotas, and metering
- SCIM provisioning and a matrix of enterprise SAML providers
- Fine-grained custom roles and policy languages
- Data residency, regional replication, and tenant sharding
- Active-active/high-availability application and database topology
- Distributed queues, Kafka, or event-bus infrastructure
- Organization hierarchies, portfolio finance, capacity planning, and timesheets
- Compliance certification bundles and legal-hold workflows
- Plugin marketplaces and arbitrary workflow builders
- White-labeling, customer-managed encryption hierarchies, and per-tenant keys
- 24/7 enterprise support machinery

## Scale-preserving seams retained now

- Stable opaque workspace, authority, actor, source, and work IDs
- Workspace scope on every authoritative and derived row
- Versioned migrations, API schemas, serialization fixtures, and portable backup bundles
- Provider/source adapters behind explicit contracts
- Idempotent reconciliation and command records
- Immutable observations and rebuildable projections
- Domain/storage boundaries that permit deliberate backend evolution without pretending SQL dialects are identical
- Correlation IDs and source watermarks

These seams do not require distributed queues, worker services, replicas, sharding, or a hosted tenancy control plane in v0.x. PostgreSQL is selected up front as the long-lived relational authority; that does not imply enterprise deployment machinery.

## Review triggers

Revisit architecture only when measured operation repeatedly crosses one or more thresholds:

- PostgreSQL lock/connection/vacuum pressure affects user-visible latency
- Reconciliation cannot meet the agreed freshness objective within one process
- A maintenance window or single-node recovery objective becomes unacceptable
- More than one legally or operationally distinct trust domain must share a deployment
- Data volume makes backup/restore exceed the agreed recovery objective
- Background work must continue independently through application upgrades
- A customer requires a capability and commits to funding its ongoing operation

Each trigger starts a design review. It does not automatically prescribe replicas, microservices, or SaaS.

## Tested v0.x envelope

The release qualification profile is:

- 20 active people and 50 repository bindings
- 100,000 retained normalized work observations
- 25,000 current projected work items
- 10 concurrent browser sessions
- one application pod and one small PostgreSQL primary
- 10 webhook events/second sustained for 10 minutes with a 50-event/second short burst
- reconciliation across all bound Forgejo repositories without overlapping the next scheduled full pass

These values include margin above the expected lab workload; they are not contractual hard limits.

### Service objectives

| Concern | v0.x objective |
|---|---|
| Interactive read API | p95 ≤ 300 ms, p99 ≤ 1 s for bounded list/detail queries inside the tested envelope |
| Local Forgejo webhook projection | p95 ≤ 10 s from accepted webhook to visible projection |
| Periodic source freshness | successful full reconciliation every 5 minutes under normal Hub conditions |
| Stale warning | visible after 15 minutes without successful source reconciliation |
| Provider outage behavior | last-known-good remains queryable immediately with stale reason |
| Backup | complete consistent backup in ≤ 10 minutes at tested volume |
| Restore | first fresh-deployment drill ≤ 30 minutes; release gate tightens to ≤ 15 minutes after three consecutive successful drills |
| Recovery point | ≤ 24 hours for scheduled backup; manual backup before every migration/upgrade |
| Planned upgrade downtime | ≤ 15 minutes during v0.x maintenance window |
| Offline operation | no loss of local read/admin/export capability when internet and vendor services are absent |

These are lab service objectives, not customer SLAs. Missing them triggers measurement and design review rather than an automatic topology rewrite.

### Required scale evidence

Retain at least 30 days of:

- PostgreSQL transaction duration, lock wait, connection saturation, transaction age, checkpoint pressure, autovacuum lag, dead tuples, and database size
- API latency/error rate by route class without workspace/repository names in metric labels
- reconciliation duration, item count, cursor progress, provider rate-limit/reset state, and stale age per source ID
- webhook queue depth, age of oldest event, duplicate count, retry count, and dead-letter count
- projection generation duration and search-index update/removal lag
- backup size/duration/result and quarterly restore-drill duration/result
- process CPU, memory, file descriptors, and restart count
- active sessions, repository-binding count, retained/current observation counts

A scale review requires repeated objective failure or a new trust-domain requirement, not a single transient spike.

### Storage and availability posture

Hub currently uses `local-path` ReadWriteOnce storage for Forgejo and Signum. Scribe's PostgreSQL primary follows that pattern initially with explicit node placement, one primary, bounded connections, graceful shutdown, and no rolling concurrent primary. The deployment does not claim high availability. If the node or local volume is lost, recovery uses the encrypted removable-media bundle and the stated RTO/RPO.

## Review rule

One transient threshold breach is an incident or tuning input, not a mandate to distribute the system. An architecture review starts when an objective is missed repeatedly across three operating windows, recovery objectives are no longer acceptable to the operator, or a second distinct trust domain is actually committed. The review must identify the measured bottleneck before selecting a remedy.

## Resolved decisions

- The upper qualification load is 20 people, 50 repositories, 100,000 retained observations, and 25,000 current items.
- Bounded reads target p95 300 ms and p99 one second; healthy Forgejo webhook projection targets p95 ten seconds.
- Full reconciliation completes within five minutes and source state becomes visibly stale after fifteen minutes.
- Backup targets ten minutes with scheduled RPO of twenty-four hours.
- Restore RTO starts at thirty minutes and tightens to fifteen minutes after three consecutive successful quarterly drills.
- Planned upgrade downtime up to fifteen minutes is acceptable in v0.x.
- Thirty days of content-free capacity, database, queue, and recovery evidence is required before a scale review.
- A single PostgreSQL primary on `local-path` ReadWriteOnce storage is accepted with no HA, replica, distributed-job, or SaaS claim.

## Open Questions

None for the v0.x operating envelope. Reopen when measured operation crosses a documented review trigger.
