+++
id = "04709955-b2e6-44b8-9259-be26d692bf91"
kind = "design_node"
title = "Application Runtime, Events, and Background Jobs"
tags = ["design", "runtime", "events", "jobs"]

[data]
title = "Application Runtime, Events, and Background Jobs"
status = "seed"
issue_type = "design"
priority = 2
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = ["a71d4303-ee03-418e-aa6f-7a39117a6c36", "56333c93-ec63-45c1-82ee-efda08881e59", "ffc9b33a-5402-46ad-9525-a7a8ee1e0bff"]
open_questions = [
  "[assumption] One process can safely host API, scheduler, webhook ingestion, and projections in the initial topology.",
  "What ordering guarantees exist per provider installation, repository, and work item?",
  "How are poison events quarantined and replayed after code fixes?",
  "What defines snapshot atomicity when sources refresh at different times?",
  "How are long provider rate-limit windows represented without retry storms?",
  "Which jobs may run concurrently and which require keyed serialization?"
]
+++

## Overview

# Application Runtime, Events, and Background Jobs

Design the long-running Scribe backing service around immutable work projections and durable integration processing.

## Scope

- Application service boundary and startup lifecycle.
- Concurrent source refresh with per-source timeout and cancellation.
- Webhook inbox, deduplication, transactional outbox, scheduled reconciliation, and retry/dead-letter handling.
- Publication of immutable generation-numbered team snapshots and incremental change events.
- Durable job leases so a later multi-worker deployment does not duplicate work.
- Graceful shutdown, crash recovery, maintenance mode, and schema migration coordination.
- Health, readiness, source freshness, and degraded-mode semantics.
- In-process scheduler backed by PostgreSQL durable jobs; separable workers or an external queue only when measured need justifies them.

The current request-driven extension runtime should become one client/adapter of the service rather than the sole process model.

## Adversarial Review Findings

- **Finding 1:** Inbox, outbox, scheduler, and snapshot publication need a transaction boundary; listing them is not a design.
- **Finding 2:** Exactly-once execution is unattainable across remote providers; semantics must be at-least-once with idempotent effects and reconciliation.
- **Finding 3:** A single generation over independently stale sources can imply false consistency; per-source observation watermarks must remain visible.
- **Finding 4:** Dead-letter queues need operator remediation and privacy controls, not indefinite payload retention.

## Open Questions

- [assumption] One process can safely host API, scheduler, webhook ingestion, and projections in the initial topology.
- What ordering guarantees exist per provider installation, repository, and work item?
- How are poison events quarantined and replayed after code fixes?
- What defines snapshot atomicity when sources refresh at different times?
- How are long provider rate-limit windows represented without retry storms?
- Which jobs may run concurrently and which require keyed serialization?
