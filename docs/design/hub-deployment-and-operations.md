+++
title = "Styrene Hub Deployment and Operations"
tags = ["design","deployment","styrene-hub","operations"]
+++

+++
id = "d84e730b-aa1e-42ba-b634-70e3c71afaa7"
kind = "design_node"

[data]
title = "Styrene Hub Deployment and Operations"
status = "seed"
issue_type = "design"
priority = 3
parent = "scribe-forge-workbench"
dependencies = []
open_questions = []
+++

## Overview

# Styrene Hub Deployment and Operations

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

## Open Questions
