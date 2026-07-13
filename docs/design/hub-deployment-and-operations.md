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
  "[assumption] Brutus k3s storage provides the durability guarantees required for SQLite.",
  "Which storage class and access mode ensure SQLite stays on one writer with safe filesystem semantics?",
  "What are the restore drill frequency and acceptable RPO/RTO?",
  "How are webhook endpoints exposed while administrative/API surfaces remain least-privilege?",
  "What resource ceilings and load profile define successful dogfood operation?",
  "How are application and database migrations coordinated with ArgoCD rollback?"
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

## Open Questions

- [assumption] Brutus k3s storage provides the durability guarantees required for SQLite.
- Which storage class and access mode ensure SQLite stays on one writer with safe filesystem semantics?
- What are the restore drill frequency and acceptable RPO/RTO?
- How are webhook endpoints exposed while administrative/API surfaces remain least-privilege?
- What resource ceilings and load profile define successful dogfood operation?
- How are application and database migrations coordinated with ArgoCD rollback?
