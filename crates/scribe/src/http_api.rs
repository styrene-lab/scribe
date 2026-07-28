//! Axum adapters for the canonical `/api/v1` read contract.

use std::sync::Arc;

use crate::authorization::{
    AuthenticatedPrincipal, AuthorizationContext, AuthorizationDecision, AuthorizationRequest,
    Authorizer, DelegationCeilingAuthorizer, WorkAction, WorkResource,
};
use crate::postgres_refresh::{ManualRefreshError, RepositoryRefresher};
use crate::projection_query::ProjectionCursor;
use crate::read_contract::{ReadClient, ReadScope, WorkDetailResponseDto, WorkListDto};
use crate::read_service::{ListWorkRequest, ReadService, ReadUseCaseError, WorkProjectionReader};
use crate::work_command::{RequestedState, WorkCommandError, WorkCommandResult, WorkCommander};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use styrene_work_model::WorkspaceId;
use uuid::Uuid;

const SUBJECT_HEADER: &str = "x-scribe-subject";
const CAPABILITIES_HEADER: &str = "x-scribe-capabilities";

// Temporary trusted-gateway scaffold only. These headers are not the Styrene
// Identity contract and must never be accepted directly from an external
// client. Production integration is Signum bearer-token validation; see
// docs/styrene-identity-boundary.md.

pub struct HttpApiState<R> {
    service: Arc<ReadService<R>>,
    refresher: Option<Arc<dyn RepositoryRefresher>>,
    commander: Option<Arc<dyn WorkCommander>>,
    authorizer: Arc<dyn Authorizer>,
}

impl<R> Clone for HttpApiState<R> {
    fn clone(&self) -> Self {
        Self {
            service: Arc::clone(&self.service),
            refresher: self.refresher.clone(),
            commander: self.commander.clone(),
            authorizer: self.authorizer.clone(),
        }
    }
}

impl<R> HttpApiState<R> {
    pub fn new(service: Arc<ReadService<R>>) -> Self {
        Self {
            service,
            refresher: None,
            commander: None,
            authorizer: Arc::new(DelegationCeilingAuthorizer),
        }
    }

    pub fn with_refresher(mut self, refresher: Arc<dyn RepositoryRefresher>) -> Self {
        self.refresher = Some(refresher);
        self
    }

    pub fn with_commander(mut self, commander: Arc<dyn WorkCommander>) -> Self {
        self.commander = Some(commander);
        self
    }

    pub fn with_authorizer(mut self, authorizer: Arc<dyn Authorizer>) -> Self {
        self.authorizer = authorizer;
        self
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct ListWorkQuery {
    pub repository_binding_id: Option<Uuid>,
    pub lifecycle_category: Option<String>,
    pub cursor_updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub cursor_id: Option<Uuid>,
    pub limit: Option<i64>,
    #[serde(default)]
    pub include_body: bool,
}

#[derive(Debug, Default, Deserialize)]
pub struct DetailQuery {
    #[serde(default)]
    pub include_body: bool,
}

#[derive(Debug, Deserialize)]
pub struct SetStateRequest {
    state: String,
}

#[derive(Debug, Serialize)]
struct ApiErrorBody {
    error: ApiErrorDetail,
}

#[derive(Debug, Serialize)]
struct ApiErrorDetail {
    code: &'static str,
    message: String,
}

pub fn router<R>(service: Arc<ReadService<R>>) -> Router
where
    R: WorkProjectionReader + 'static,
{
    router_with_state(HttpApiState::new(service))
}

pub fn router_with_state<R>(state: HttpApiState<R>) -> Router
where
    R: WorkProjectionReader + 'static,
{
    Router::new()
        .route("/health/live", get(liveness))
        .route("/health/ready", get(readiness::<R>))
        .route(
            "/api/v1/workspaces/{workspace_id}/work-items",
            get(list_work_items::<R>),
        )
        .route(
            "/api/v1/workspaces/{workspace_id}/work-items/{work_item_id}",
            get(get_work_item::<R>),
        )
        .route(
            "/api/v1/workspaces/{workspace_id}/work-items/{work_item_id}/commands/set-state",
            post(set_work_item_state::<R>),
        )
        .route(
            "/api/v1/workspaces/{workspace_id}/repositories/{repository_binding_id}/refresh",
            post(refresh_repository_binding::<R>),
        )
        .with_state(state)
}

#[derive(Debug, Serialize)]
struct HealthResponse {
    status: &'static str,
}

async fn liveness() -> Json<HealthResponse> {
    Json(HealthResponse { status: "live" })
}

async fn readiness<R>(
    State(state): State<HttpApiState<R>>,
) -> Result<Json<HealthResponse>, ApiError>
where
    R: WorkProjectionReader,
{
    state
        .service
        .ready()
        .await
        .map_err(|_| ApiError::unavailable("read service is not ready"))?;
    Ok(Json(HealthResponse { status: "ready" }))
}

async fn list_work_items<R>(
    State(state): State<HttpApiState<R>>,
    Path(workspace_id): Path<String>,
    headers: HeaderMap,
    Query(query): Query<ListWorkQuery>,
) -> Result<Json<WorkListDto>, ApiError>
where
    R: WorkProjectionReader,
{
    let scope = read_scope(
        workspace_id,
        &headers,
        query.include_body,
        state.authorizer.as_ref(),
    )?;
    let cursor = match (query.cursor_updated_at, query.cursor_id) {
        (Some(updated_at), Some(id)) => Some(ProjectionCursor { updated_at, id }),
        (None, None) => None,
        _ => {
            return Err(ApiError::bad_request(
                "cursor_updated_at and cursor_id must be supplied together",
            ));
        }
    };
    let page = state
        .service
        .list_work(
            &scope,
            ReadClient::Http,
            ListWorkRequest {
                repository_binding_id: query.repository_binding_id,
                lifecycle_category: query.lifecycle_category,
                cursor,
                limit: query.limit,
            },
        )
        .await?;
    Ok(Json(page))
}

async fn get_work_item<R>(
    State(state): State<HttpApiState<R>>,
    Path((workspace_id, work_item_id)): Path<(String, String)>,
    headers: HeaderMap,
    Query(query): Query<DetailQuery>,
) -> Result<Json<WorkDetailResponseDto>, ApiError>
where
    R: WorkProjectionReader,
{
    let scope = read_scope(
        workspace_id,
        &headers,
        query.include_body,
        state.authorizer.as_ref(),
    )?;
    Ok(Json(state.service.get_work(&scope, &work_item_id).await?))
}

async fn set_work_item_state<R>(
    State(state): State<HttpApiState<R>>,
    Path((workspace_id, work_item_id)): Path<(String, Uuid)>,
    headers: HeaderMap,
    Json(request): Json<SetStateRequest>,
) -> Result<Json<WorkCommandResult>, ApiError>
where
    R: WorkProjectionReader,
{
    let principal = principal_from_headers(&headers)?;
    authorize(
        state.authorizer.as_ref(),
        &principal,
        WorkAction::SetState,
        WorkResource::work_item(workspace_id.clone(), work_item_id.to_string()),
    )?;
    let requested = RequestedState::parse(&request.state).map_err(ApiError::from_command)?;
    let workspace_id = Uuid::parse_str(&workspace_id)
        .map_err(|_| ApiError::bad_request("workspace_id must be a UUID"))?;
    let commander = state
        .commander
        .as_ref()
        .ok_or_else(|| ApiError::unavailable("work commands are not configured"))?;
    Ok(Json(
        commander
            .set_state(
                workspace_id,
                work_item_id,
                principal.subject.as_str(),
                requested,
            )
            .await
            .map_err(ApiError::from_command)?,
    ))
}

fn principal_from_headers(headers: &HeaderMap) -> Result<AuthenticatedPrincipal, ApiError> {
    let subject = headers
        .get(SUBJECT_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| ApiError::unauthorized("missing authenticated subject"))?;
    let delegated_scopes = headers
        .get(CAPABILITIES_HEADER)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|scope| !scope.is_empty());
    AuthenticatedPrincipal::new(subject, delegated_scopes)
        .map_err(|error| ApiError::unauthorized(error.to_string()))
}

fn authorize(
    authorizer: &dyn Authorizer,
    principal: &AuthenticatedPrincipal,
    action: WorkAction,
    resource: WorkResource,
) -> Result<(), ApiError> {
    match authorizer.authorize(&AuthorizationRequest {
        principal,
        action,
        resource,
        context: AuthorizationContext::default(),
    }) {
        AuthorizationDecision::Allow => Ok(()),
        AuthorizationDecision::Deny { message, .. } => Err(ApiError::forbidden(message)),
    }
}

async fn refresh_repository_binding<R>(
    State(state): State<HttpApiState<R>>,
    Path((workspace_id, repository_binding_id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
) -> Result<Json<crate::reconciliation::RefreshReport>, ApiError>
where
    R: WorkProjectionReader,
{
    let principal = principal_from_headers(&headers)?;
    authorize(
        state.authorizer.as_ref(),
        &principal,
        WorkAction::RefreshRepository,
        WorkResource::repository(workspace_id.to_string(), repository_binding_id.to_string()),
    )?;
    let refresher = state
        .refresher
        .as_ref()
        .ok_or_else(|| ApiError::unavailable("repository refresh is not configured"))?;
    let report = refresher
        .refresh(workspace_id, repository_binding_id)
        .await
        .map_err(ApiError::from_refresh)?;
    Ok(Json(report))
}

fn read_scope(
    workspace_id: String,
    headers: &HeaderMap,
    include_body: bool,
    authorizer: &dyn Authorizer,
) -> Result<ReadScope, ApiError> {
    let principal = principal_from_headers(headers)?;
    let action = if include_body {
        WorkAction::ReadBody
    } else {
        WorkAction::Read
    };
    authorize(
        authorizer,
        &principal,
        action,
        WorkResource::workspace(workspace_id.clone()),
    )?;
    let workspace_id = WorkspaceId::new(workspace_id)
        .map_err(|error| ApiError::bad_request(format!("invalid workspace id: {error}")))?;
    Ok(ReadScope {
        workspace_id,
        repository_binding_ids: None,
        include_body,
    })
}

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }
    fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "unauthorized", message)
    }
    fn forbidden(message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, "forbidden", message)
    }
    fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "invalid_request", message)
    }
    fn unavailable(message: impl Into<String>) -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, "unavailable", message)
    }
    fn from_command(error: WorkCommandError) -> Self {
        match error {
            WorkCommandError::NotFound => Self::new(
                StatusCode::NOT_FOUND,
                "work_item_not_found",
                error.to_string(),
            ),
            WorkCommandError::UnsupportedProvider(_) | WorkCommandError::InvalidState(_) => {
                Self::bad_request(error.to_string())
            }
            WorkCommandError::CredentialUnavailable(_) => Self::new(
                StatusCode::FAILED_DEPENDENCY,
                "credential_unavailable",
                error.to_string(),
            ),
            WorkCommandError::Database(_)
            | WorkCommandError::Provider(_)
            | WorkCommandError::Refresh(_) => Self::new(
                StatusCode::BAD_GATEWAY,
                "work_command_failed",
                "authoritative work command failed",
            ),
        }
    }
    fn from_refresh(error: ManualRefreshError) -> Self {
        match error {
            ManualRefreshError::BindingNotFound => Self::new(
                StatusCode::NOT_FOUND,
                "repository_binding_not_found",
                error.to_string(),
            ),
            ManualRefreshError::UnsupportedProvider(_) => Self::bad_request(error.to_string()),
            ManualRefreshError::CredentialUnavailable(_) => Self::new(
                StatusCode::FAILED_DEPENDENCY,
                "credential_unavailable",
                error.to_string(),
            ),
            ManualRefreshError::InvalidSource(_) => Self::bad_request(error.to_string()),
            ManualRefreshError::Database(_) | ManualRefreshError::Refresh(_) => Self::new(
                StatusCode::BAD_GATEWAY,
                "refresh_failed",
                "repository refresh failed",
            ),
        }
    }
}

impl From<ReadUseCaseError> for ApiError {
    fn from(error: ReadUseCaseError) -> Self {
        match error {
            ReadUseCaseError::RepositoryForbidden => {
                Self::forbidden("repository is outside the delegated read scope")
            }
            ReadUseCaseError::Contract(error) => Self::bad_request(error.to_string()),
            ReadUseCaseError::Store(_) => Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "read service failed",
            ),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(ApiErrorBody {
                error: ApiErrorDetail {
                    code: self.code,
                    message: self.message,
                },
            }),
        )
            .into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use tower::ServiceExt;

    use crate::forge::{ForgeIssue, IssueState};
    use crate::observation::{ForgeObservationBinding, normalize_forge_issue};
    use crate::projection_query::{ProjectionFilter, ProjectionPage};
    use styrene_work_model::{InstallationId, SourceId, WorkItem};

    #[derive(Clone)]
    struct MemoryReader {
        item: WorkItem,
    }

    #[async_trait]
    impl WorkProjectionReader for MemoryReader {
        async fn list(
            &self,
            _workspace_id: &WorkspaceId,
            _filter: &ProjectionFilter,
            _cursor: Option<&ProjectionCursor>,
            _limit: i64,
        ) -> Result<ProjectionPage, String> {
            Ok(ProjectionPage {
                items: vec![self.item.clone()],
                next_cursor: None,
            })
        }

        async fn get(
            &self,
            _workspace_id: &WorkspaceId,
            _work_item_id: &str,
        ) -> Result<WorkItem, String> {
            Ok(self.item.clone())
        }
    }

    fn fixture() -> Arc<ReadService<MemoryReader>> {
        let item = normalize_forge_issue(
            &ForgeObservationBinding {
                workspace_id: WorkspaceId::new("styrene-lab").unwrap(),
                installation_id: InstallationId::new("forgejo-hub").unwrap(),
                source_id: SourceId::new("forgejo-scribe").unwrap(),
                forge_kind: "forgejo".into(),
                repository: "styrene-lab/scribe".into(),
            },
            &ForgeIssue {
                number: 42,
                title: "Untrusted <title>".into(),
                body: "sensitive body".into(),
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
        .item;
        Arc::new(ReadService::new(MemoryReader { item }))
    }

    #[derive(Clone)]
    struct MemoryCommander;

    #[async_trait]
    impl WorkCommander for MemoryCommander {
        async fn set_state(
            &self,
            _workspace_id: Uuid,
            work_item_id: Uuid,
            actor_subject: &str,
            state: RequestedState,
        ) -> Result<WorkCommandResult, WorkCommandError> {
            assert_eq!(actor_subject, "user:recovery-operator");
            Ok(WorkCommandResult {
                audit_event_id: Uuid::nil(),
                work_item_id,
                state: state.as_str(),
                refresh_run_id: Uuid::nil(),
            })
        }
    }

    #[tokio::test]
    async fn set_state_requires_subject_and_capability_then_dispatches() {
        let service = fixture();
        let workspace_id = Uuid::new_v4();
        let item_id = Uuid::new_v4();
        let app =
            router_with_state(HttpApiState::new(service).with_commander(Arc::new(MemoryCommander)));
        let uri =
            format!("/api/v1/workspaces/{workspace_id}/work-items/{item_id}/commands/set-state");
        let request = || {
            Request::builder()
                .method("POST")
                .uri(&uri)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"state":"closed"}"#))
                .unwrap()
        };
        assert_eq!(
            app.clone().oneshot(request()).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        let forbidden = Request::builder()
            .method("POST")
            .uri(&uri)
            .header("content-type", "application/json")
            .header(SUBJECT_HEADER, "user:recovery-operator")
            .body(Body::from(r#"{"state":"closed"}"#))
            .unwrap();
        assert_eq!(
            app.clone().oneshot(forbidden).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
        let permitted = Request::builder()
            .method("POST")
            .uri(&uri)
            .header("content-type", "application/json")
            .header(SUBJECT_HEADER, "user:recovery-operator")
            .header(CAPABILITIES_HEADER, "work:state:set")
            .body(Body::from(r#"{"state":"closed"}"#))
            .unwrap();
        let response = app.oneshot(permitted).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["work_item_id"], item_id.to_string());
        assert_eq!(body["state"], "closed");
    }

    #[tokio::test]
    async fn health_endpoints_are_public_and_report_ready() {
        for (path, expected) in [("/health/live", "live"), ("/health/ready", "ready")] {
            let response = router(fixture())
                .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let body = to_bytes(response.into_body(), 1024).await.unwrap();
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&body).unwrap()["status"],
                expected
            );
        }
    }

    #[tokio::test]
    async fn list_requires_an_authenticated_subject() {
        let response = router(fixture())
            .oneshot(
                Request::builder()
                    .uri("/api/v1/workspaces/styrene-lab/work-items")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn list_uses_shared_contract_and_omits_body() {
        let response = router(fixture())
            .oneshot(
                Request::builder()
                    .uri("/api/v1/workspaces/styrene-lab/work-items")
                    .header(SUBJECT_HEADER, "signum:operator")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
        let page: WorkListDto = serde_json::from_slice(&body).unwrap();
        assert_eq!(page.items[0].title, "Untrusted <title>");
    }

    #[tokio::test]
    async fn detail_requires_body_capability_when_requested() {
        let response = router(fixture()).oneshot(
            Request::builder()
                .uri("/api/v1/workspaces/styrene-lab/work-items/forgejo:issue-42?include_body=true")
                .header(SUBJECT_HEADER, "signum:operator")
                .body(Body::empty()).unwrap(),
        ).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
}
