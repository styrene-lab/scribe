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
  "[assumption] The upper dogfood load is 20 active people, 50 repositories, and 100,000 retained work observations.",
  "What freshness, API latency, backup duration, and restore duration objectives should define the tested envelope?",
  "How much planned downtime is acceptable for Hub upgrades during v0.x?",
  "Which metrics must be retained to demonstrate that a scale trigger has actually occurred?",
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

## Open Questions

- [assumption] The upper dogfood load is 20 active people, 50 repositories, and 100,000 retained work observations.
- What freshness, API latency, backup duration, and restore duration objectives should define the tested envelope?
- How much planned downtime is acceptable for Hub upgrades during v0.x?
- Which metrics must be retained to demonstrate that a scale trigger has actually occurred?
