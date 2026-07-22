//! Authority-routed work commands with append-only PostgreSQL audit evidence.

use std::sync::Arc;

use async_trait::async_trait;
use serde::Serialize;
use tokio::sync::Mutex;
use tokio_postgres::Client;
use uuid::Uuid;

use crate::forge::{ForgeClient, IssueState, UpdateIssue};
use crate::postgres_refresh::{CredentialResolver, ManualRefreshError, RepositoryRefresher};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestedState {
    Open,
    Closed,
}

impl RequestedState {
    pub fn parse(value: &str) -> Result<Self, WorkCommandError> {
        match value {
            "open" => Ok(Self::Open),
            "closed" => Ok(Self::Closed),
            _ => Err(WorkCommandError::InvalidState(value.to_owned())),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
        }
    }
}

impl From<RequestedState> for IssueState {
    fn from(value: RequestedState) -> Self {
        match value {
            RequestedState::Open => Self::Open,
            RequestedState::Closed => Self::Closed,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkCommandResult {
    pub audit_event_id: Uuid,
    pub work_item_id: Uuid,
    pub state: &'static str,
    pub refresh_run_id: Uuid,
}

#[derive(Debug, thiserror::Error)]
pub enum WorkCommandError {
    #[error("database error: {0}")]
    Database(#[from] tokio_postgres::Error),
    #[error("work item was not found or is not forge-authoritative")]
    NotFound,
    #[error("unsupported work state: {0}")]
    InvalidState(String),
    #[error("credential {0} is unavailable")]
    CredentialUnavailable(String),
    #[error("provider kind {0} does not support work commands")]
    UnsupportedProvider(String),
    #[error("provider mutation failed: {0}")]
    Provider(String),
    #[error("provider mutation succeeded but projection refresh failed: {0}")]
    Refresh(#[from] ManualRefreshError),
}

#[derive(Debug)]
struct CommandTarget {
    repository_binding_id: Uuid,
    provider_kind: String,
    installation_id: Uuid,
    base_url: String,
    credential_ref: String,
    owner: String,
    repository: String,
    issue_number: u64,
}

#[derive(Debug)]
struct AuditEvent<'a> {
    workspace_id: Uuid,
    work_item_id: Uuid,
    target: &'a CommandTarget,
    actor: &'a str,
    state: RequestedState,
    outcome: &'a str,
    error: Option<&'a str>,
}

#[async_trait]
pub trait WorkCommander: Send + Sync {
    async fn set_state(
        &self,
        workspace_id: Uuid,
        work_item_id: Uuid,
        actor_subject: &str,
        state: RequestedState,
    ) -> Result<WorkCommandResult, WorkCommandError>;
}

pub struct PostgresWorkCommander {
    client: Arc<Mutex<Client>>,
    credentials: Arc<dyn CredentialResolver>,
    refresher: Arc<dyn RepositoryRefresher>,
}

impl PostgresWorkCommander {
    pub async fn connect(
        database_url: &str,
        credentials: Arc<dyn CredentialResolver>,
    ) -> Result<Self, WorkCommandError> {
        let (client, connection) = tokio_postgres::connect(database_url, tokio_postgres::NoTls).await?;
        tokio::spawn(async move {
            if let Err(error) = connection.await {
                tracing::error!(%error, "work command PostgreSQL connection failed");
            }
        });
        let client = Arc::new(Mutex::new(client));
        let refresher = Arc::new(
            crate::postgres_refresh::PostgresRepositoryRefresher::connect(
                database_url,
                credentials.clone(),
            )
            .await
            .map_err(WorkCommandError::Refresh)?,
        );
        Ok(Self::new(client, credentials, refresher))
    }

    pub fn new(
        client: Arc<Mutex<Client>>,
        credentials: Arc<dyn CredentialResolver>,
        refresher: Arc<dyn RepositoryRefresher>,
    ) -> Self {
        Self { client, credentials, refresher }
    }

    async fn target(&self, workspace_id: Uuid, work_item_id: Uuid) -> Result<CommandTarget, WorkCommandError> {
        let client = self.client.lock().await;
        let row = client.query_opt(
            "SELECT w.repository_binding_id, i.provider_kind, i.id, i.base_url, i.credential_ref, r.owner, r.name, o.native_number\n\
             FROM current_work_items w\n\
             JOIN repository_bindings r ON r.workspace_id=w.workspace_id AND r.id=w.repository_binding_id\n\
             JOIN provider_installations i ON i.workspace_id=r.workspace_id AND i.id=r.installation_id\n\
             JOIN forge_issue_observations o ON o.workspace_id=w.workspace_id AND o.id=w.source_observation_id\n\
             WHERE w.workspace_id=$1 AND w.id=$2 AND w.authority_kind='forge' AND r.enabled=TRUE AND i.enabled=TRUE",
            &[&workspace_id, &work_item_id],
        ).await?.ok_or(WorkCommandError::NotFound)?;
        let number: i64 = row.get(7);
        Ok(CommandTarget {
            repository_binding_id: row.get(0), provider_kind: row.get(1), installation_id: row.get(2),
            base_url: row.get(3), credential_ref: row.get(4), owner: row.get(5), repository: row.get(6),
            issue_number: u64::try_from(number).map_err(|_| WorkCommandError::NotFound)?,
        })
    }

    async fn audit(&self, event: AuditEvent<'_>) -> Result<Uuid, WorkCommandError> {
        let id = Uuid::new_v4();
        self.client.lock().await.execute(
            "INSERT INTO work_command_audit_events (workspace_id,id,work_item_id,repository_binding_id,actor_subject,command_kind,requested_value,authority_kind,outcome,error_summary) VALUES ($1,$2,$3,$4,$5,'set_state',$6,'forge',$7,$8)",
            &[&event.workspace_id, &id, &event.work_item_id, &event.target.repository_binding_id, &event.actor, &event.state.as_str(), &event.outcome, &event.error],
        ).await?;
        Ok(id)
    }
}

#[async_trait]
impl WorkCommander for PostgresWorkCommander {
    async fn set_state(&self, workspace_id: Uuid, work_item_id: Uuid, actor_subject: &str, state: RequestedState) -> Result<WorkCommandResult, WorkCommandError> {
        let target = self.target(workspace_id, work_item_id).await?;
        let token = self.credentials.resolve(&target.credential_ref).ok_or_else(|| WorkCommandError::CredentialUnavailable(target.credential_ref.clone()))?;
        let endpoint = crate::forge::ForgeEndpoint { id: target.installation_id.to_string(), kind: match target.provider_kind.as_str() { "github" => crate::forge::ForgeKind::GitHub, "forgejo" => crate::forge::ForgeKind::Forgejo, other => return Err(WorkCommandError::UnsupportedProvider(other.to_owned())) }, base_url: target.base_url.clone(), token_secret: Some(target.credential_ref.clone()) };
        let forge: Box<dyn ForgeClient> = match target.provider_kind.as_str() {
            "github" => Box::new(crate::clients::github::GitHubForgeClient::new(endpoint, Some(token))),
            "forgejo" => Box::new(crate::clients::forgejo::ForgejoForgeClient::new(endpoint, Some(token))),
            other => return Err(WorkCommandError::UnsupportedProvider(other.to_owned())),
        };
        let update = UpdateIssue { state: Some(state.into()), ..Default::default() };
        if let Err(error) = forge.update_issue(&target.owner, &target.repository, target.issue_number, &update).await {
            let summary = error.to_string();
            self.audit(AuditEvent { workspace_id, work_item_id, target: &target, actor: actor_subject, state, outcome: "failed", error: Some(&summary) }).await?;
            return Err(WorkCommandError::Provider(summary));
        }
        let refresh = match self
            .refresher
            .refresh(workspace_id, target.repository_binding_id)
            .await
        {
            Ok(refresh) => refresh,
            Err(error) => {
                let summary = format!("provider mutation succeeded but projection refresh failed: {error}");
                self.audit(AuditEvent {
                    workspace_id,
                    work_item_id,
                    target: &target,
                    actor: actor_subject,
                    state,
                    outcome: "failed",
                    error: Some(&summary),
                })
                .await?;
                return Err(WorkCommandError::Refresh(error));
            }
        };
        let audit_event_id = self.audit(AuditEvent { workspace_id, work_item_id, target: &target, actor: actor_subject, state, outcome: "succeeded", error: None }).await?;
        Ok(WorkCommandResult { audit_event_id, work_item_id, state: state.as_str(), refresh_run_id: refresh.run_id })
    }
}
