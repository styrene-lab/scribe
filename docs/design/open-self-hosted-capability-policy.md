+++
id = "973b1086-7146-47db-8030-d25062c59fbd"
kind = "design_node"
title = "Open Self-Hosted Capability Policy"
tags = ["design", "governance", "self-hosted", "licensing"]

[data]
title = "Open Self-Hosted Capability Policy"
status = "exploring"
issue_type = "decision"
priority = 0
parent = "12310d63-358d-424c-a679-0f4dcde22ac5"
dependencies = []
open_questions = [
  "[assumption] Managed operation and support are sufficient future commercial surfaces without runtime feature entitlements.",
  "Which repository-level governance mechanism should prevent accidental introduction of entitlement checks?",
  "Should this policy be promoted to a Styrene-wide architecture decision outside the Scribe repository?",
  "How are third-party integrations with their own license requirements disclosed without making them Scribe correctness dependencies?",
]
+++

## Overview

# Open Self-Hosted Capability Policy

Record the product and architecture policy that distinguishes the Styrene lab nucleus from self-hosted products whose operational capabilities depend on vendor entitlements.

## Policy

A self-hosted Styrene deployment must not require a remote license or entitlement service to retain functionality that protects, administers, exports, or interoperates with operator-owned data.

The following capabilities remain available in supported self-hosted builds:

- Identity integration and local account recovery
- Workspace and membership administration
- Authorization and provider installation management
- Audit evidence and security event export
- Backup, restore, migration, and complete data export
- Publicly documented APIs and interoperability contracts
- Health, metrics, diagnostics, and upgrade tooling
- Offline/degraded operation within the declared topology
- Source and relation provenance

## Sustainable commercial boundaries

Styrene may charge for managed hosting, installation, upgrades, backup operations, support, training, dedicated environments, federation operation, compliance assistance, and contractual service levels. Payment buys labor, infrastructure, and accountable operation; it does not remotely unlock essential behavior in an operator-owned binary.

## Architectural consequences

- No feature-entitlement client in Scribe's correctness path.
- No periodic vendor call required for continued operation.
- No license expiry that disables audit, administration, export, backup, API access, or identity.
- Offline Hub operation is a release acceptance criterion.
- Derived state remains rebuildable and canonical/export formats remain documented.
- Commercial deployment metadata, if introduced, is operational configuration and cannot alter local data access or safety behavior.

## Scope discipline

This policy does not mean Scribe must implement every enterprise feature for free. It means unimplemented features stay absent rather than existing behind an entitlement gate. Enterprise capabilities enter the product only when concrete users and operating evidence justify their maintenance cost.

## Open Questions

- [assumption] Managed operation and support are sufficient future commercial surfaces without runtime feature entitlements.
- Which repository-level governance mechanism should prevent accidental introduction of entitlement checks?
- Should this policy be promoted to a Styrene-wide architecture decision outside the Scribe repository?
- How are third-party integrations with their own license requirements disclosed without making them Scribe correctness dependencies?
