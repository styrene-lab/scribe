//! Forge issue normalization into the upstream Styrene work contract.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use styrene_work_model::{
    ActorId, ActorKind, ActorRef, AuthorityRef, ExternalRef, InstallationId, Priority, SourceId,
    SourceKind, SourceWatermark, TombstoneReason, WorkAuthority, WorkCapabilities, WorkCapability,
    WorkFacets, WorkId, WorkItem, WorkKind, WorkLifecycle, WorkOrigin, WorkProvenance,
    WorkRevision, WorkState, WorkVisibility, WorkspaceId,
};

use crate::forge::{ForgeIssue, ForgeTombstoneReason, IssueState};

/// Workspace and forge identity required to normalize one repository observation.
#[derive(Clone, Debug)]
pub struct ForgeObservationBinding {
    pub workspace_id: WorkspaceId,
    pub installation_id: InstallationId,
    pub source_id: SourceId,
    pub forge_kind: String,
    pub repository: String,
}

/// A normalized item and the source watermark that produced it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ObservedWorkItem {
    pub item: WorkItem,
    pub watermark: SourceWatermark,
}

/// Convert one forge issue into a stable, workspace-scoped work observation.
///
/// Unknown provider fields belong in typed facets rather than changing identity.
pub fn normalize_forge_issue(
    binding: &ForgeObservationBinding,
    issue: &ForgeIssue,
) -> styrene_work_model::Result<ObservedWorkItem> {
    let native_id = format!("{}#{}", binding.repository, issue.number);
    let work_id = WorkId::new(binding.forge_kind.as_str(), native_id.as_str())?;
    let revision = WorkRevision::Provider {
        revision: issue.updated_at.to_rfc3339(),
        etag: None,
    };

    let lifecycle = match issue.state {
        IssueState::Open => WorkLifecycle {
            category: WorkState::Active,
            native_state: "open".into(),
            workflow: None,
            terminal: false,
            inferred: false,
        },
        IssueState::Closed => WorkLifecycle {
            category: WorkState::Completed,
            native_state: "closed".into(),
            workflow: None,
            terminal: true,
            inferred: false,
        },
    };

    let mut supported = BTreeSet::new();
    supported.insert(WorkCapability::SetState);
    supported.insert(WorkCapability::SetAssignee);
    supported.insert(WorkCapability::EditBody);

    let actor = issue
        .author_id
        .as_deref()
        .map(|id| {
            Ok::<ActorRef, styrene_work_model::WorkError>(ActorRef {
                id: ActorId::new(format!("{}-{id}", binding.forge_kind))?,
                kind: ActorKind::Provider,
                display_name: issue.author.clone(),
            })
        })
        .transpose()?;

    let visibility = match issue.tombstone {
        Some(ForgeTombstoneReason::Deleted) => WorkVisibility::Tombstone {
            reason: TombstoneReason::Deleted,
            removed_at: issue.updated_at,
        },
        Some(ForgeTombstoneReason::AccessRevoked) => WorkVisibility::Tombstone {
            reason: TombstoneReason::AccessRevoked,
            removed_at: issue.updated_at,
        },
        Some(ForgeTombstoneReason::SourceRemoved) => WorkVisibility::Tombstone {
            reason: TombstoneReason::SourceRemoved,
            removed_at: issue.updated_at,
        },
        Some(ForgeTombstoneReason::Unknown) => WorkVisibility::Tombstone {
            reason: TombstoneReason::Unknown,
            removed_at: issue.updated_at,
        },
        None => WorkVisibility::Present,
    };

    let mut extensions = BTreeMap::new();
    extensions.insert("repository".into(), json!(binding.repository));
    extensions.insert("provider_number".into(), json!(issue.number));
    extensions.insert("labels".into(), json!(issue.labels));
    extensions.insert("assignees".into(), json!(issue.assignees));
    if let Some(milestone) = &issue.milestone {
        extensions.insert("milestone".into(), json!(milestone));
    }
    if let Some(raw_state) = &issue.raw_state {
        extensions.insert(
            "provider_raw_state".into(),
            Value::String(raw_state.clone()),
        );
    }

    let item = WorkItem {
        id: work_id,
        workspace_id: binding.workspace_id.clone(),
        kind: WorkKind::Task,
        authority: AuthorityRef {
            kind: WorkAuthority::Forge,
            installation_id: binding.installation_id.clone(),
        },
        title: issue.title.clone(),
        lifecycle,
        priority: Priority::Unspecified,
        body: issue.body.clone(),
        tags: issue.labels.clone(),
        assignee: issue.assignees.first().cloned(),
        relations: Vec::new(),
        refs: vec![ExternalRef::new("forge", issue.url.clone())],
        capabilities: WorkCapabilities { supported },
        provenance: WorkProvenance {
            origin: WorkOrigin {
                source_id: binding.source_id.clone(),
                source_kind: SourceKind::Forge,
                installation_id: binding.installation_id.clone(),
            },
            observed_at: issue.updated_at,
            revision: Some(revision.clone()),
            projection_version: 1,
            inferred_fields: Vec::new(),
        },
        actor,
        visibility,
        facets: WorkFacets {
            extensions,
            ..WorkFacets::default()
        },
    };

    Ok(ObservedWorkItem {
        item,
        watermark: SourceWatermark {
            observed_at: issue.updated_at,
            cursor: None,
            revision: Some(revision),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    fn binding() -> ForgeObservationBinding {
        ForgeObservationBinding {
            workspace_id: WorkspaceId::new("styrene-lab").unwrap(),
            installation_id: InstallationId::new("forgejo-hub").unwrap(),
            source_id: SourceId::new("forgejo-scribe").unwrap(),
            forge_kind: "forgejo".into(),
            repository: "styrene-lab/scribe".into(),
        }
    }

    fn issue() -> ForgeIssue {
        ForgeIssue {
            number: 42,
            title: "Bounded read projection".into(),
            body: "Implement the first read slice".into(),
            state: IssueState::Open,
            labels: vec!["gate-1".into()],
            milestone: None,
            assignees: vec!["maintainer".into()],
            author_id: Some("7".into()),
            author: Some("Maintainer".into()),
            raw_state: None,
            tombstone: None,
            created_at: Utc.with_ymd_and_hms(2026, 7, 1, 12, 0, 0).unwrap(),
            updated_at: Utc.with_ymd_and_hms(2026, 7, 2, 12, 0, 0).unwrap(),
            closed_at: None,
            url: "https://forge.example/styrene-lab/scribe/issues/42".into(),
        }
    }

    #[test]
    fn normalizes_stable_identity_and_provenance() {
        let observed = normalize_forge_issue(&binding(), &issue()).unwrap();
        assert_eq!(
            observed.item.id.to_string(),
            "forgejo:styrene-lab/scribe#42"
        );
        assert_eq!(observed.item.workspace_id.as_str(), "styrene-lab");
        assert_eq!(
            observed.item.authority.installation_id.as_str(),
            "forgejo-hub"
        );
        assert_eq!(
            observed.item.provenance.origin.source_id.as_str(),
            "forgejo-scribe"
        );
        assert!(matches!(observed.item.visibility, WorkVisibility::Present));
        assert!(
            observed
                .item
                .capabilities
                .supports(WorkCapability::SetState)
        );
    }

    #[test]
    fn preserves_tombstone_without_erasing_identity() {
        let mut deleted = issue();
        deleted.tombstone = Some(ForgeTombstoneReason::Deleted);
        let observed = normalize_forge_issue(&binding(), &deleted).unwrap();
        assert_eq!(
            observed.item.id.to_string(),
            "forgejo:styrene-lab/scribe#42"
        );
        assert!(matches!(
            observed.item.visibility,
            WorkVisibility::Tombstone {
                reason: TombstoneReason::Deleted,
                ..
            }
        ));
    }
}
