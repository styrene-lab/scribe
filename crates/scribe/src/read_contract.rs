//! Shared read-use-case DTOs for HTTP and MCP adapters.

use serde::{Deserialize, Serialize};
use styrene_work_model::{WorkItem, WorkspaceId};

use crate::projection_query::{MAX_PAGE_SIZE, ProjectionCursor, ProjectionPage};

pub const READ_CONTRACT_VERSION: &str = "scribe.read.v1";
pub const DEFAULT_MCP_PAGE_SIZE: i64 = 25;
pub const MAX_MCP_PAGE_SIZE: i64 = 50;

/// Transport-independent authorization scope established before a read use case runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadScope {
    pub workspace_id: WorkspaceId,
    pub repository_binding_ids: Option<Vec<uuid::Uuid>>,
    pub include_body: bool,
}

impl ReadScope {
    pub fn permits_repository(&self, repository_binding_id: uuid::Uuid) -> bool {
        self.repository_binding_ids
            .as_ref()
            .is_none_or(|ids| ids.contains(&repository_binding_id))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadMetadata {
    pub contract_version: String,
    pub workspace_id: String,
    pub freshness: FreshnessDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreshnessDto {
    pub observed_at: chrono::DateTime<chrono::Utc>,
    pub stale: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkSummaryDto {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub lifecycle: String,
    pub authority: String,
    pub observed_at: chrono::DateTime<chrono::Utc>,
    pub stale: bool,
    pub canonical_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkDetailDto {
    #[serde(flatten)]
    pub summary: WorkSummaryDto,
    pub body: RedactedField<String>,
    pub tags: Vec<String>,
    pub assignee: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", content = "value", rename_all = "snake_case")]
pub enum RedactedField<T> {
    Value(T),
    OmittedByDefault,
    RedactedByPolicy,
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkListDto {
    pub metadata: ReadMetadata,
    pub items: Vec<WorkSummaryDto>,
    pub next_cursor: Option<ProjectionCursor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkDetailResponseDto {
    pub metadata: ReadMetadata,
    pub item: WorkDetailDto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadClient {
    Http,
    Mcp,
}

#[derive(Debug, thiserror::Error)]
pub enum ReadContractError {
    #[error("read limit must be between 1 and {maximum}")]
    InvalidLimit { maximum: i64 },
    #[error("work item belongs to a different workspace")]
    WorkspaceMismatch,
}

pub fn bounded_limit(client: ReadClient, requested: Option<i64>) -> Result<i64, ReadContractError> {
    let (default, maximum) = match client {
        ReadClient::Http => (crate::projection_query::DEFAULT_PAGE_SIZE, MAX_PAGE_SIZE),
        ReadClient::Mcp => (DEFAULT_MCP_PAGE_SIZE, MAX_MCP_PAGE_SIZE),
    };
    let limit = requested.unwrap_or(default);
    if !(1..=maximum).contains(&limit) {
        return Err(ReadContractError::InvalidLimit { maximum });
    }
    Ok(limit)
}

pub fn list_response(
    scope: &ReadScope,
    page: ProjectionPage,
) -> Result<WorkListDto, ReadContractError> {
    ensure_workspace(scope, page.items.iter())?;
    let observed_at = page
        .items
        .iter()
        .map(|item| item.provenance.observed_at)
        .min()
        .unwrap_or_else(chrono::Utc::now);
    let items = page.items.iter().map(work_summary).collect();
    Ok(WorkListDto {
        metadata: metadata(scope, observed_at),
        items,
        next_cursor: page.next_cursor,
    })
}

pub fn detail_response(
    scope: &ReadScope,
    item: &WorkItem,
) -> Result<WorkDetailResponseDto, ReadContractError> {
    ensure_workspace(scope, std::iter::once(item))?;
    let body = if !scope.include_body {
        RedactedField::OmittedByDefault
    } else if item.body.is_empty() {
        RedactedField::Absent
    } else {
        RedactedField::Value(item.body.clone())
    };
    Ok(WorkDetailResponseDto {
        metadata: metadata(scope, item.provenance.observed_at),
        item: WorkDetailDto {
            summary: work_summary(item),
            body,
            tags: item.tags.clone(),
            assignee: item.assignee.clone(),
        },
    })
}

fn metadata(scope: &ReadScope, observed_at: chrono::DateTime<chrono::Utc>) -> ReadMetadata {
    ReadMetadata {
        contract_version: READ_CONTRACT_VERSION.into(),
        workspace_id: scope.workspace_id.to_string(),
        freshness: FreshnessDto {
            observed_at,
            stale: false,
        },
    }
}

fn ensure_workspace<'a>(
    scope: &ReadScope,
    items: impl Iterator<Item = &'a WorkItem>,
) -> Result<(), ReadContractError> {
    if items
        .into_iter()
        .any(|item| item.workspace_id != scope.workspace_id)
    {
        return Err(ReadContractError::WorkspaceMismatch);
    }
    Ok(())
}

fn work_summary(item: &WorkItem) -> WorkSummaryDto {
    WorkSummaryDto {
        id: item.id.to_string(),
        kind: format!("{:?}", item.kind).to_lowercase(),
        title: item.title.clone(),
        lifecycle: item.lifecycle.native_state.clone(),
        authority: format!("{:?}", item.authority.kind).to_lowercase(),
        observed_at: item.provenance.observed_at,
        stale: false,
        canonical_url: item.refs.first().map(|reference| reference.locator.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::{ForgeIssue, IssueState};
    use crate::observation::{ForgeObservationBinding, normalize_forge_issue};
    use styrene_work_model::{InstallationId, SourceId};

    fn item() -> WorkItem {
        let binding = ForgeObservationBinding {
            workspace_id: WorkspaceId::new("styrene-lab").unwrap(),
            installation_id: InstallationId::new("forgejo-hub").unwrap(),
            source_id: SourceId::new("forgejo-scribe").unwrap(),
            forge_kind: "forgejo".into(),
            repository: "styrene-lab/scribe".into(),
        };
        normalize_forge_issue(
            &binding,
            &ForgeIssue {
                number: 42,
                title: "Bounded read projection".into(),
                body: "untrusted provider body".into(),
                state: IssueState::Open,
                labels: vec!["gate-4".into()],
                milestone: None,
                assignees: vec![],
                author_id: None,
                author: None,
                raw_state: Some("open".into()),
                tombstone: None,
                created_at: "2026-07-13T12:00:00Z".parse().unwrap(),
                updated_at: "2026-07-13T13:00:00Z".parse().unwrap(),
                closed_at: None,
                url: "https://forge.example/styrene-lab/scribe/issues/42".into(),
            },
        )
        .unwrap()
        .item
    }

    fn scope(include_body: bool) -> ReadScope {
        ReadScope {
            workspace_id: WorkspaceId::new("styrene-lab").unwrap(),
            repository_binding_ids: None,
            include_body,
        }
    }

    #[test]
    fn mcp_limit_is_narrower_than_http_limit() {
        assert_eq!(bounded_limit(ReadClient::Mcp, None).unwrap(), 25);
        assert!(bounded_limit(ReadClient::Mcp, Some(51)).is_err());
        assert_eq!(bounded_limit(ReadClient::Http, Some(200)).unwrap(), 200);
    }

    #[test]
    fn body_is_omitted_by_default_and_explicit_when_allowed() {
        let item = item();
        let omitted = detail_response(&scope(false), &item).unwrap();
        assert_eq!(omitted.item.body, RedactedField::OmittedByDefault);
        let included = detail_response(&scope(true), &item).unwrap();
        assert_eq!(
            included.item.body,
            RedactedField::Value("untrusted provider body".into())
        );
    }

    #[test]
    fn workspace_mismatch_is_rejected_before_projection() {
        let mut other = scope(false);
        other.workspace_id = WorkspaceId::new("other-lab").unwrap();
        assert!(matches!(
            detail_response(&other, &item()),
            Err(ReadContractError::WorkspaceMismatch)
        ));
    }

    #[test]
    fn summary_carries_provenance_and_canonical_link() {
        let response = detail_response(&scope(false), &item()).unwrap();
        assert_eq!(response.metadata.contract_version, READ_CONTRACT_VERSION);
        assert_eq!(
            response.item.summary.canonical_url.as_deref(),
            Some("https://forge.example/styrene-lab/scribe/issues/42")
        );
        assert_eq!(
            response.item.summary.observed_at.to_rfc3339(),
            "2026-07-13T13:00:00+00:00"
        );
    }
}
