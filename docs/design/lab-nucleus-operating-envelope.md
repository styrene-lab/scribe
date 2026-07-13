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
open_questions = [
  "Should the 30-minute RTO be reduced after three successful quarterly restore drills?",
]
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
- One Scribe application process and one SQLite writer
- Background reconciliation in-process
- Planned maintenance windows are acceptable
- Hub-local backup and restore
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
- Versioned migrations, API schemas, and serialization fixtures
- Provider/source adapters behind explicit contracts
- Idempotent reconciliation and command records
- Immutable observations and rebuildable projections
- Storage and job interfaces that do not leak SQLite-specific types into the domain
- Correlation IDs and source watermarks

These seams do not require implementing a second backend, queue, worker service, or tenancy control plane in v0.x.

## Review triggers

Revisit architecture only when measured operation repeatedly crosses one or more thresholds:

- SQLite write contention or lock wait affects user-visible latency
- Reconciliation cannot meet the agreed freshness objective within one process
- A maintenance window or single-node recovery objective becomes unacceptable
- More than one legally or operationally distinct trust domain must share a deployment
- Data volume makes backup/restore exceed the agreed recovery objective
- Background work must continue independently through application upgrades
- A customer requires a capability and commits to funding its ongoing operation

Each trigger starts a design review. It does not automatically prescribe PostgreSQL, microservices, or SaaS.

## Tested v0.x envelope

The release qualification profile is:

- 20 active people and 50 repository bindings
- 100,000 retained normalized work observations
- 25,000 current projected work items
- 10 concurrent browser sessions
- one application pod and one SQLite writer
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
| Restore | fresh deployment usable in ≤ 30 minutes after backup is supplied |
| Recovery point | ≤ 24 hours for scheduled backup; manual backup before every migration/upgrade |
| Planned upgrade downtime | ≤ 15 minutes during v0.x maintenance window |
| Offline operation | no loss of local read/admin/export capability when internet and vendor services are absent |

These are lab service objectives, not customer SLAs. Missing them triggers measurement and design review rather than an automatic topology rewrite.

### Required scale evidence

Retain at least 30 days of:

- SQLite transaction duration, busy/lock wait, WAL size/checkpoint duration, and database size
- API latency/error rate by route class without workspace/repository names in metric labels
- reconciliation duration, item count, cursor progress, provider rate-limit/reset state, and stale age per source ID
- webhook queue depth, age of oldest event, duplicate count, retry count, and dead-letter count
- projection generation duration and search-index update/removal lag
- backup size/duration/result and quarterly restore-drill duration/result
- process CPU, memory, file descriptors, and restart count
- active sessions, repository-binding count, retained/current observation counts

A scale review requires repeated objective failure or a new trust-domain requirement, not a single transient spike.

### Storage and availability posture

Hub currently uses `local-path` ReadWriteOnce storage for Forgejo and Signum. Scribe follows that pattern initially with one replica, explicit node placement, graceful shutdown, WAL checkpoint before migration backup, and no rolling concurrent writer. The deployment does not claim high availability. If the node or local volume is lost, recovery uses backup and the stated RTO/RPO.

## Resolved decisions

- The upper qualification load is 20 people, 50 repositories, 100,000 retained observations, and 25,000 current items.
- Reads target p95 300 ms; local webhook projection targets p95 10 seconds.
- Normal reconciliation is five minutes; source state becomes visibly stale after fifteen minutes.
- Backup targets ten minutes, restore thirty minutes, and scheduled RPO twenty-four hours.
- Planned upgrade downtime up to fifteen minutes is acceptable in v0.x.
- Thirty days of capacity and queue/storage evidence is required before a scale review.
- `local-path` ReadWriteOnce and one explicitly placed replica are accepted with no HA claim.

## Tested service objectives

The v0.x envelope is qualified against:

- 20 active people
- 50 bound repositories
- 100,000 retained observations
- 25,000 current projected work items
- 10 concurrent interactive browser sessions
- Steady-state Forgejo reconciliation completing within 5 minutes
- Webhook-to-visible projection p95 ≤ 10 seconds when the provider and Hub are healthy
- Read API p95 ≤ 300 ms and p99 ≤ 1 second for bounded work/engagement queries at the tested envelope
- Source state marked stale after 15 minutes without a successful Forgejo refresh during normal operation
- Daily backup completing within 10 minutes
- Restore into a clean deployment within 30 minutes
- RPO ≤ 24 hours plus provider reconciliation for provider-owned observations
- Planned upgrade downtime ≤ 15 minutes

These are lab service objectives and release-test targets, not external contractual SLAs.

## Scale evidence metrics

Retain at least 30 days of:

- SQLite transaction duration, busy/lock wait, WAL size, and checkpoint duration
- Database and retained-observation growth
- Query latency by bounded endpoint class
- Reconciliation duration, page count, item count, error class, stale age, and provider rate-limit headroom
- Webhook ingest-to-projection latency and deduplication rate
- Job queue depth, oldest job age, retries, poison/dead-letter count, and lease recovery
- Backup duration/size/age and restore-drill duration
- Process CPU, memory, restart count, and graceful-shutdown duration
- Concurrent sessions and request rate

Metrics use opaque workspace/source/repository IDs and never work titles, bodies, usernames, emails, or tokens as labels.

## Review rule

One transient threshold breach is an incident or tuning input, not a mandate to distribute the system. An architecture review starts when an objective is missed repeatedly across three operating windows, recovery objectives are no longer acceptable to the operator, or a second distinct trust domain is actually committed. The review must identify the measured bottleneck before selecting a remedy.

## Resolved decisions

- The upper dogfood qualification target is 20 people, 50 repositories, 100,000 retained observations, and 25,000 current items.
- Healthy Forgejo changes should become visible within 10 seconds at p95; full reconciliation completes within five minutes.
- Normal Forgejo data becomes visibly stale after fifteen minutes without successful refresh.
- Bounded read queries target 300 ms p95 and one second p99.
- RPO is 24 hours and RTO is 30 minutes; upgrades may use up to fifteen minutes planned downtime.
- Thirty days of scale evidence is retained with content-free labels.
- Repeated measured failure—not anticipated enterprise growth—triggers architecture review.

## Open Questions

- Should the 30-minute RTO be reduced after three successful quarterly restore drills?
