//! Transport-independent execution of Scribe read use cases.

use async_trait::async_trait;
use styrene_work_model::{WorkItem, WorkspaceId};
use uuid::Uuid;

use crate::projection_query::{ProjectionCursor, ProjectionFilter, ProjectionPage};
use crate::read_contract::{
    ReadClient, ReadContractError, ReadScope, WorkDetailResponseDto, WorkListDto, bounded_limit,
    detail_response, list_response,
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListWorkRequest {
    pub repository_binding_id: Option<Uuid>,
    pub lifecycle_category: Option<String>,
    pub cursor: Option<ProjectionCursor>,
    pub limit: Option<i64>,
}

#[derive(Debug, thiserror::Error)]
pub enum ReadUseCaseError {
    #[error(transparent)]
    Contract(#[from] ReadContractError),
    #[error("read store error: {0}")]
    Store(String),
    #[error("requested repository is outside the delegated read scope")]
    RepositoryForbidden,
}

pub type Result<T> = std::result::Result<T, ReadUseCaseError>;

#[async_trait]
pub trait WorkProjectionReader: Send + Sync {
    async fn ready(&self) -> std::result::Result<(), String> {
        Ok(())
    }

    async fn list(
        &self,
        workspace_id: &WorkspaceId,
        filter: &ProjectionFilter,
        cursor: Option<&ProjectionCursor>,
        limit: i64,
    ) -> std::result::Result<ProjectionPage, String>;

    async fn get(
        &self,
        workspace_id: &WorkspaceId,
        work_item_id: &str,
    ) -> std::result::Result<WorkItem, String>;
}

#[derive(Clone)]
pub struct ReadService<R> {
    reader: R,
}

impl<R> ReadService<R>
where
    R: WorkProjectionReader,
{
    pub fn new(reader: R) -> Self {
        Self { reader }
    }

    pub async fn ready(&self) -> Result<()> {
        self.reader.ready().await.map_err(ReadUseCaseError::Store)
    }

    pub async fn list_work(
        &self,
        scope: &ReadScope,
        client: ReadClient,
        request: ListWorkRequest,
    ) -> Result<WorkListDto> {
        if request
            .repository_binding_id
            .is_some_and(|id| !scope.permits_repository(id))
        {
            return Err(ReadUseCaseError::RepositoryForbidden);
        }
        let limit = bounded_limit(client, request.limit)?;
        let filter = ProjectionFilter {
            repository_binding_id: request.repository_binding_id,
            lifecycle_category: request.lifecycle_category,
        };
        let page = self
            .reader
            .list(&scope.workspace_id, &filter, request.cursor.as_ref(), limit)
            .await
            .map_err(ReadUseCaseError::Store)?;
        list_response(scope, page).map_err(Into::into)
    }

    pub async fn get_work(
        &self,
        scope: &ReadScope,
        work_item_id: &str,
    ) -> Result<WorkDetailResponseDto> {
        let item = self
            .reader
            .get(&scope.workspace_id, work_item_id)
            .await
            .map_err(ReadUseCaseError::Store)?;
        detail_response(scope, &item).map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::{ForgeIssue, IssueState};
    use crate::observation::{ForgeObservationBinding, normalize_forge_issue};
    use std::sync::{Arc, Mutex};
    use styrene_work_model::{InstallationId, SourceId};

    #[derive(Clone)]
    struct FakeReader {
        item: WorkItem,
        last_filter: Arc<Mutex<Option<ProjectionFilter>>>,
    }

    #[async_trait]
    impl WorkProjectionReader for FakeReader {
        async fn list(
            &self,
            _workspace_id: &WorkspaceId,
            filter: &ProjectionFilter,
            _cursor: Option<&ProjectionCursor>,
            _limit: i64,
        ) -> std::result::Result<ProjectionPage, String> {
            *self.last_filter.lock().unwrap() = Some(filter.clone());
            Ok(ProjectionPage {
                items: vec![self.item.clone()],
                next_cursor: None,
            })
        }

        async fn get(
            &self,
            _workspace_id: &WorkspaceId,
            _work_item_id: &str,
        ) -> std::result::Result<WorkItem, String> {
            Ok(self.item.clone())
        }
    }

    fn item() -> WorkItem {
        normalize_forge_issue(
            &ForgeObservationBinding {
                workspace_id: WorkspaceId::new("styrene-lab").unwrap(),
                installation_id: InstallationId::new("forgejo-hub").unwrap(),
                source_id: SourceId::new("forgejo-scribe").unwrap(),
                forge_kind: "forgejo".into(),
                repository: "styrene-lab/scribe".into(),
            },
            &ForgeIssue {
                number: 42,
                title: "Read contract".into(),
                body: "provider body".into(),
                state: IssueState::Open,
                labels: vec![],
                milestone: None,
                assignees: vec![],
                author_id: None,
                author: None,
                raw_state: Some("open".into()),
                tombstone: None,
                created_at: "2026-07-13T12:00:00Z".parse().unwrap(),
                updated_at: "2026-07-13T13:00:00Z".parse().unwrap(),
                closed_at: None,
                url: "https://forge.example/issues/42".into(),
            },
        )
        .unwrap()
        .item
    }

    fn scope(repositories: Option<Vec<Uuid>>) -> ReadScope {
        ReadScope {
            workspace_id: WorkspaceId::new("styrene-lab").unwrap(),
            repository_binding_ids: repositories,
            include_body: false,
        }
    }

    #[tokio::test]
    async fn repository_scope_is_enforced_before_store_access() {
        let allowed = Uuid::new_v4();
        let reader = FakeReader {
            item: item(),
            last_filter: Arc::new(Mutex::new(None)),
        };
        let service = ReadService::new(reader.clone());
        let error = service
            .list_work(
                &scope(Some(vec![allowed])),
                ReadClient::Mcp,
                ListWorkRequest {
                    repository_binding_id: Some(Uuid::new_v4()),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err();
        assert!(matches!(error, ReadUseCaseError::RepositoryForbidden));
        assert!(reader.last_filter.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn http_and_mcp_share_projection_and_differ_only_by_ceiling() {
        let reader = FakeReader {
            item: item(),
            last_filter: Arc::new(Mutex::new(None)),
        };
        let service = ReadService::new(reader);
        let request = ListWorkRequest {
            limit: Some(50),
            ..Default::default()
        };
        let http = service
            .list_work(&scope(None), ReadClient::Http, request.clone())
            .await
            .unwrap();
        let mcp = service
            .list_work(&scope(None), ReadClient::Mcp, request)
            .await
            .unwrap();
        assert_eq!(http.items, mcp.items);
        assert_eq!(http.metadata, mcp.metadata);
    }
}
