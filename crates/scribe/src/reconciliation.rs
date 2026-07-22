//! Provider-to-PostgreSQL reconciliation for one repository binding.
//!
//! Fetching remains provider-authoritative. Each completed page is normalized and
//! persisted as immutable observations; refresh-run state records success or a
//! bounded failure without deleting the last-known-good projection.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use styrene_work_model::{InstallationId, SourceId, WorkspaceId};
use tokio::sync::Mutex;
use tokio_postgres::Client;
use uuid::Uuid;

use crate::forge::{ForgeClient, ForgeError, ForgeIssue, ListOpts};
use crate::observation::{ForgeObservationBinding, normalize_forge_issue};
use crate::observation_store::{PersistObservation, persist_observation};

const PAGE_SIZE: u32 = 100;
const MAX_PAGES: u32 = 100;

#[derive(Clone, Debug)]
pub struct RepositoryRefreshBinding {
    pub workspace_id: Uuid,
    pub installation_id: Uuid,
    pub source_id: SourceId,
    pub repository_binding_id: Uuid,
    pub forge_kind: String,
    pub owner: String,
    pub repository: String,
}

impl RepositoryRefreshBinding {
    fn observation_binding(&self) -> Result<ForgeObservationBinding, RefreshError> {
        Ok(ForgeObservationBinding {
            workspace_id: WorkspaceId::new(self.workspace_id.to_string())?,
            installation_id: InstallationId::new(self.installation_id.to_string())?,
            source_id: self.source_id.clone(),
            forge_kind: self.forge_kind.clone(),
            repository: format!("{}/{}", self.owner, self.repository),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct RefreshReport {
    pub run_id: Uuid,
    pub pages_fetched: u32,
    pub issues_seen: usize,
    pub observations_inserted: usize,
    pub projections_advanced: usize,
    pub watermark_observed_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefreshFailureStatus {
    Failed,
    RateLimited,
}

impl RefreshFailureStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Failed => "failed",
            Self::RateLimited => "rate_limited",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RefreshError {
    #[error("forge refresh failed: {0}")]
    Forge(#[from] ForgeError),
    #[error("observation normalization failed: {0}")]
    Work(#[from] styrene_work_model::WorkError),
    #[error("observation persistence failed: {0}")]
    Observation(#[from] crate::observation_store::ObservationStoreError),
    #[error("refresh state persistence failed: {0}")]
    Database(#[from] tokio_postgres::Error),
    #[error("provider returned at least {MAX_PAGES} pages; refusing an unbounded refresh")]
    PageLimit,
}

impl RefreshError {
    pub fn failure_status(&self) -> RefreshFailureStatus {
        match self {
            Self::Forge(ForgeError::RateLimited { .. }) => RefreshFailureStatus::RateLimited,
            _ => RefreshFailureStatus::Failed,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Forge(ForgeError::NotFound(_)) => "provider_not_found",
            Self::Forge(ForgeError::Unauthorized(_)) => "provider_unauthorized",
            Self::Forge(ForgeError::Forbidden(_)) => "provider_forbidden",
            Self::Forge(ForgeError::RateLimited { .. }) => "provider_rate_limited",
            Self::Forge(ForgeError::Validation(_)) => "provider_validation",
            Self::Forge(ForgeError::Network(_)) => "provider_network",
            Self::Forge(ForgeError::Api { .. }) => "provider_api",
            Self::Work(_) => "normalization_invalid",
            Self::Observation(_) => "observation_persistence",
            Self::Database(_) => "refresh_persistence",
            Self::PageLimit => "provider_page_limit",
        }
    }
}

#[async_trait]
pub trait ObservationSink: Send + Sync {
    async fn begin(
        &self,
        binding: &RepositoryRefreshBinding,
        run_id: Uuid,
    ) -> Result<(), RefreshError>;
    async fn persist(
        &self,
        binding: &RepositoryRefreshBinding,
        issue: &ForgeIssue,
    ) -> Result<(bool, bool), RefreshError>;
    async fn succeed(
        &self,
        binding: &RepositoryRefreshBinding,
        report: &RefreshReport,
    ) -> Result<(), RefreshError>;
    async fn fail(
        &self,
        binding: &RepositoryRefreshBinding,
        run_id: Uuid,
        error: &RefreshError,
    ) -> Result<(), RefreshError>;
}

pub struct PostgresObservationSink {
    client: Arc<Mutex<Client>>,
}

impl PostgresObservationSink {
    pub fn new(client: Arc<Mutex<Client>>) -> Self {
        Self { client }
    }
}

#[async_trait]
impl ObservationSink for PostgresObservationSink {
    async fn begin(
        &self,
        binding: &RepositoryRefreshBinding,
        run_id: Uuid,
    ) -> Result<(), RefreshError> {
        let client = self.client.lock().await;
        client
            .execute(
                "INSERT INTO source_refresh_runs (workspace_id, id, repository_binding_id, status, started_at)\n\
                 VALUES ($1, $2, $3, 'running', now())",
                &[&binding.workspace_id, &run_id, &binding.repository_binding_id],
            )
            .await?;
        Ok(())
    }

    async fn persist(
        &self,
        binding: &RepositoryRefreshBinding,
        issue: &ForgeIssue,
    ) -> Result<(bool, bool), RefreshError> {
        let observed = normalize_forge_issue(&binding.observation_binding()?, issue)?;
        let mut client = self.client.lock().await;
        let result = persist_observation(
            &mut client,
            PersistObservation {
                workspace_id: binding.workspace_id,
                repository_binding_id: binding.repository_binding_id,
                observed: &observed,
            },
        )
        .await?;
        Ok((result.inserted, result.projection_advanced))
    }

    async fn succeed(
        &self,
        binding: &RepositoryRefreshBinding,
        report: &RefreshReport,
    ) -> Result<(), RefreshError> {
        let cursor = report.pages_fetched.to_string();
        let client = self.client.lock().await;
        client
            .execute(
                "UPDATE source_refresh_runs SET status = 'succeeded', cursor_value = $4,\n\
                    watermark_observed_at = $5, finished_at = now()\n\
                 WHERE workspace_id = $1 AND id = $2 AND repository_binding_id = $3\n\
                    AND status = 'running'",
                &[
                    &binding.workspace_id,
                    &report.run_id,
                    &binding.repository_binding_id,
                    &cursor,
                    &report.watermark_observed_at,
                ],
            )
            .await?;
        Ok(())
    }

    async fn fail(
        &self,
        binding: &RepositoryRefreshBinding,
        run_id: Uuid,
        error: &RefreshError,
    ) -> Result<(), RefreshError> {
        let status = error.failure_status().as_str();
        let code = error.code();
        let summary = bounded_summary(error);
        let client = self.client.lock().await;
        client
            .execute(
                "UPDATE source_refresh_runs SET status = $4, finished_at = now(),\n\
                    error_code = $5, error_summary = $6\n\
                 WHERE workspace_id = $1 AND id = $2 AND repository_binding_id = $3\n\
                    AND status = 'running'",
                &[
                    &binding.workspace_id,
                    &run_id,
                    &binding.repository_binding_id,
                    &status,
                    &code,
                    &summary,
                ],
            )
            .await?;
        Ok(())
    }
}

pub async fn refresh_repository(
    forge: &dyn ForgeClient,
    sink: &dyn ObservationSink,
    binding: &RepositoryRefreshBinding,
) -> Result<RefreshReport, RefreshError> {
    let run_id = Uuid::new_v4();
    sink.begin(binding, run_id).await?;

    let result = refresh_started(forge, sink, binding, run_id).await;
    match &result {
        Ok(report) => sink.succeed(binding, report).await?,
        Err(error) => {
            // Preserve the provider/persistence error as the primary result. A refresh-state
            // write failure is observable separately through database health and logging.
            if let Err(record_error) = sink.fail(binding, run_id, error).await {
                tracing::error!(%run_id, error = %record_error, "failed to record repository refresh failure");
            }
        }
    }
    result
}

async fn refresh_started(
    forge: &dyn ForgeClient,
    sink: &dyn ObservationSink,
    binding: &RepositoryRefreshBinding,
    run_id: Uuid,
) -> Result<RefreshReport, RefreshError> {
    let mut report = RefreshReport {
        run_id,
        pages_fetched: 0,
        issues_seen: 0,
        observations_inserted: 0,
        projections_advanced: 0,
        watermark_observed_at: None,
    };

    for page in 1..=MAX_PAGES {
        let issues = forge
            .list_issues(
                &binding.owner,
                &binding.repository,
                &ListOpts {
                    page: Some(page),
                    per_page: Some(PAGE_SIZE),
                    ..ListOpts::default()
                },
            )
            .await?;
        report.pages_fetched += 1;

        let page_len = issues.len();
        for issue in issues {
            report.issues_seen += 1;
            report.watermark_observed_at = Some(
                report
                    .watermark_observed_at
                    .map_or(issue.updated_at, |current| current.max(issue.updated_at)),
            );
            let (inserted, advanced) = sink.persist(binding, &issue).await?;
            report.observations_inserted += usize::from(inserted);
            report.projections_advanced += usize::from(advanced);
        }

        if page_len < PAGE_SIZE as usize {
            return Ok(report);
        }
    }

    Err(RefreshError::PageLimit)
}

fn bounded_summary(error: &RefreshError) -> String {
    const LIMIT: usize = 512;
    let value = error.to_string();
    if value.chars().count() <= LIMIT {
        value
    } else {
        value.chars().take(LIMIT).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::Mutex as StdMutex;

    use crate::forge::{
        CreateIssue, CreateRepo, CreateWebhook, ForgeEndpoint, ForgeKind, ForgeLabel,
        ForgeMilestone, ForgeRepo, ForgeResult, ForgeWebhook, IssueState, UpdateIssue,
    };

    use super::*;

    struct FakeForge {
        endpoint: ForgeEndpoint,
        pages: StdMutex<VecDeque<ForgeResult<Vec<ForgeIssue>>>>,
        requested: StdMutex<Vec<(u32, u32)>>,
    }

    #[async_trait]
    impl ForgeClient for FakeForge {
        fn kind(&self) -> ForgeKind {
            ForgeKind::Forgejo
        }
        fn endpoint(&self) -> &ForgeEndpoint {
            &self.endpoint
        }
        async fn list_issues(
            &self,
            _: &str,
            _: &str,
            opts: &ListOpts,
        ) -> ForgeResult<Vec<ForgeIssue>> {
            self.requested
                .lock()
                .unwrap()
                .push((opts.page.unwrap(), opts.per_page.unwrap()));
            self.pages.lock().unwrap().pop_front().unwrap()
        }
        async fn get_issue(&self, _: &str, _: &str, _: u64) -> ForgeResult<ForgeIssue> {
            unimplemented!()
        }
        async fn create_issue(&self, _: &str, _: &str, _: &CreateIssue) -> ForgeResult<ForgeIssue> {
            unimplemented!()
        }
        async fn update_issue(
            &self,
            _: &str,
            _: &str,
            _: u64,
            _: &UpdateIssue,
        ) -> ForgeResult<ForgeIssue> {
            unimplemented!()
        }
        async fn list_labels(&self, _: &str, _: &str) -> ForgeResult<Vec<ForgeLabel>> {
            unimplemented!()
        }
        async fn list_milestones(&self, _: &str, _: &str) -> ForgeResult<Vec<ForgeMilestone>> {
            unimplemented!()
        }
        async fn list_repos(&self, _: &str) -> ForgeResult<Vec<ForgeRepo>> {
            unimplemented!()
        }
        async fn create_repo(&self, _: &str, _: &CreateRepo) -> ForgeResult<ForgeRepo> {
            unimplemented!()
        }
        async fn create_webhook(
            &self,
            _: &str,
            _: &str,
            _: &CreateWebhook,
        ) -> ForgeResult<ForgeWebhook> {
            unimplemented!()
        }
    }

    #[derive(Default)]
    struct FakeSink {
        begun: StdMutex<Vec<Uuid>>,
        persisted: StdMutex<Vec<u64>>,
        succeeded: StdMutex<Vec<RefreshReport>>,
        failed: StdMutex<Vec<(Uuid, &'static str)>>,
    }

    #[async_trait]
    impl ObservationSink for FakeSink {
        async fn begin(
            &self,
            _: &RepositoryRefreshBinding,
            run_id: Uuid,
        ) -> Result<(), RefreshError> {
            self.begun.lock().unwrap().push(run_id);
            Ok(())
        }
        async fn persist(
            &self,
            _: &RepositoryRefreshBinding,
            issue: &ForgeIssue,
        ) -> Result<(bool, bool), RefreshError> {
            self.persisted.lock().unwrap().push(issue.number);
            Ok((true, true))
        }
        async fn succeed(
            &self,
            _: &RepositoryRefreshBinding,
            report: &RefreshReport,
        ) -> Result<(), RefreshError> {
            self.succeeded.lock().unwrap().push(report.clone());
            Ok(())
        }
        async fn fail(
            &self,
            _: &RepositoryRefreshBinding,
            run_id: Uuid,
            error: &RefreshError,
        ) -> Result<(), RefreshError> {
            self.failed.lock().unwrap().push((run_id, error.code()));
            Ok(())
        }
    }

    fn binding() -> RepositoryRefreshBinding {
        RepositoryRefreshBinding {
            workspace_id: Uuid::new_v4(),
            installation_id: Uuid::new_v4(),
            source_id: SourceId::new("forgejo-source").unwrap(),
            repository_binding_id: Uuid::new_v4(),
            forge_kind: "forgejo".into(),
            owner: "styrene-lab".into(),
            repository: "scribe".into(),
        }
    }

    fn issue(number: u64, updated_at: DateTime<Utc>) -> ForgeIssue {
        ForgeIssue {
            number,
            title: format!("issue {number}"),
            body: String::new(),
            state: IssueState::Open,
            labels: vec![],
            milestone: None,
            assignees: vec![],
            author_id: None,
            author: None,
            raw_state: Some("open".into()),
            tombstone: None,
            created_at: updated_at,
            updated_at,
            closed_at: None,
            url: format!("https://forge/issues/{number}"),
        }
    }

    fn forge(pages: Vec<ForgeResult<Vec<ForgeIssue>>>) -> FakeForge {
        FakeForge {
            endpoint: ForgeEndpoint {
                id: "test".into(),
                kind: ForgeKind::Forgejo,
                base_url: "https://forge".into(),
                token_secret: None,
            },
            pages: StdMutex::new(pages.into()),
            requested: StdMutex::new(vec![]),
        }
    }

    #[tokio::test]
    async fn refresh_paginates_persists_and_records_success() {
        let now = Utc::now();
        let first: Vec<_> = (1..=100).map(|number| issue(number, now)).collect();
        let provider = forge(vec![
            Ok(first),
            Ok(vec![issue(101, now + chrono::Duration::seconds(1))]),
        ]);
        let sink = FakeSink::default();
        let report = refresh_repository(&provider, &sink, &binding())
            .await
            .unwrap();
        assert_eq!((report.pages_fetched, report.issues_seen), (2, 101));
        assert_eq!(
            (report.observations_inserted, report.projections_advanced),
            (101, 101)
        );
        assert_eq!(
            provider.requested.lock().unwrap().as_slice(),
            &[(1, 100), (2, 100)]
        );
        assert_eq!(sink.succeeded.lock().unwrap().len(), 1);
        assert!(sink.failed.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn provider_failure_records_failure_without_success() {
        let provider = forge(vec![Err(ForgeError::Network("offline".into()))]);
        let sink = FakeSink::default();
        let error = refresh_repository(&provider, &sink, &binding())
            .await
            .unwrap_err();
        assert_eq!(error.code(), "provider_network");
        assert!(sink.persisted.lock().unwrap().is_empty());
        assert!(sink.succeeded.lock().unwrap().is_empty());
        assert_eq!(sink.failed.lock().unwrap().len(), 1);
    }

    #[test]
    fn rate_limit_has_distinct_run_status_and_summaries_are_bounded() {
        let error = RefreshError::Forge(ForgeError::RateLimited {
            reset_at: "later".into(),
        });
        assert_eq!(error.failure_status(), RefreshFailureStatus::RateLimited);
        let long = RefreshError::Forge(ForgeError::Network("x".repeat(700)));
        assert_eq!(bounded_summary(&long).chars().count(), 512);
    }
}
