//! Forge reconciliation engine — detects changes in remote forge observations.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::engagement::RepoBinding;
use crate::forge::{ForgeClient, ForgeIssue, ForgeResult, IssueState, ListOpts};

/// Content hash for change detection.
pub fn content_hash(title: &str, body: &str, state: &str, labels: &[String]) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    title.hash(&mut hasher);
    body.hash(&mut hasher);
    state.hash(&mut hasher);
    labels.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn issue_state_str(state: IssueState) -> &'static str {
    match state {
        IssueState::Open => "open",
        IssueState::Closed => "closed",
    }
}

pub fn issue_hash(issue: &ForgeIssue) -> String {
    content_hash(
        &issue.title,
        &issue.body,
        issue_state_str(issue.state),
        &issue.labels,
    )
}

// ── Sync tracking (shared with mapper) ──────────────────────────────────────

/// Tracks the mapping between a local record and a forge issue.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IssueMap {
    /// Scribe-local observation record ID.
    pub local_id: Uuid,
    pub board_id: Uuid,
    pub forge_org: String,
    pub forge_repo: String,
    pub forge_issue_number: u64,
    pub last_synced: DateTime<Utc>,
    /// Content hash at last sync — used for change detection.
    pub last_hash: Option<String>,
    /// Forge issue URL — provenance tracking.
    pub forge_url: Option<String>,
}

// ── Sync operations ─────────────────────────────────────────────────────────

/// An operation the caller should apply after sync.
#[derive(Debug, Clone)]
pub enum SyncOp {
    /// New issue found on forge — create a local record.
    CreateLocal { issue: ForgeIssue, local_id: Uuid },
    /// Existing mapped issue changed on forge — update local record.
    UpdateLocal {
        local_id: Uuid,
        issue: ForgeIssue,
        new_hash: String,
    },
    /// Local record pushed to forge — new issue created.
    CreatedRemote { local_id: Uuid, issue_number: u64 },
    /// Local record pushed to forge — existing issue updated.
    UpdatedRemote {
        local_id: Uuid,
        issue_number: u64,
        new_hash: String,
    },
}

// ── Sync engine ─────────────────────────────────────────────────────────────

/// The sync engine detects changes between local state and a remote forge.
/// It operates directly on provider observations.
pub struct SyncEngine<'a> {
    client: &'a dyn ForgeClient,
}

impl<'a> SyncEngine<'a> {
    pub fn new(client: &'a dyn ForgeClient) -> Self {
        Self { client }
    }

    /// Pull issues from the forge and compute what changed.
    pub async fn pull_issues(
        &self,
        binding: &RepoBinding,
        existing_maps: &[IssueMap],
    ) -> ForgeResult<Vec<SyncOp>> {
        let issues = self
            .client
            .list_issues(
                &binding.forge_org,
                &binding.forge_repo,
                &ListOpts::default(),
            )
            .await?;

        info!(
            forge = %binding.full_name(),
            count = issues.len(),
            "pulled issues from forge"
        );

        let mut ops = Vec::new();

        for issue in issues {
            let hash = issue_hash(&issue);

            match existing_maps
                .iter()
                .find(|m| m.forge_issue_number == issue.number)
            {
                Some(map) => {
                    if map.last_hash.as_deref() != Some(&hash) {
                        debug!(issue = issue.number, "issue changed since last sync");
                        ops.push(SyncOp::UpdateLocal {
                            local_id: map.local_id,
                            issue,
                            new_hash: hash,
                        });
                    }
                }
                None => {
                    let local_id = Uuid::new_v4();
                    ops.push(SyncOp::CreateLocal { issue, local_id });
                }
            }
        }

        Ok(ops)
    }

    /// Push local changes to the forge.
    /// `items` are (local_id, title, body, state, labels) tuples.
    pub async fn push_changes(
        &self,
        binding: &RepoBinding,
        existing_maps: &[IssueMap],
        items: &[(Uuid, String, String, IssueState, Vec<String>)],
    ) -> ForgeResult<Vec<SyncOp>> {
        let mut ops = Vec::new();

        for (local_id, title, body, state, labels) in items {
            match existing_maps.iter().find(|m| m.local_id == *local_id) {
                Some(map) => {
                    // Update existing forge issue
                    let update = crate::forge::UpdateIssue {
                        title: Some(title.clone()),
                        body: Some(body.clone()),
                        state: Some(*state),
                        labels: Some(labels.clone()),
                        ..Default::default()
                    };
                    match self
                        .client
                        .update_issue(
                            &binding.forge_org,
                            &binding.forge_repo,
                            map.forge_issue_number,
                            &update,
                        )
                        .await
                    {
                        Ok(issue) => {
                            let hash = issue_hash(&issue);
                            ops.push(SyncOp::UpdatedRemote {
                                local_id: *local_id,
                                issue_number: issue.number,
                                new_hash: hash,
                            });
                        }
                        Err(e) => {
                            warn!(local_id = %local_id, error = %e, "failed to push update");
                        }
                    }
                }
                None => {
                    // Create new forge issue
                    let create = crate::forge::CreateIssue {
                        title: title.clone(),
                        body: body.clone(),
                        labels: labels.clone(),
                        milestone: None,
                        assignees: Vec::new(),
                    };
                    match self
                        .client
                        .create_issue(&binding.forge_org, &binding.forge_repo, &create)
                        .await
                    {
                        Ok(issue) => {
                            ops.push(SyncOp::CreatedRemote {
                                local_id: *local_id,
                                issue_number: issue.number,
                            });
                        }
                        Err(e) => {
                            warn!(local_id = %local_id, error = %e, "failed to create issue");
                        }
                    }
                }
            }
        }

        Ok(ops)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::*;

    struct MockForgeClient {
        issues: Vec<ForgeIssue>,
        created: std::sync::Mutex<Vec<CreateIssue>>,
    }

    impl MockForgeClient {
        fn new(issues: Vec<ForgeIssue>) -> Self {
            Self {
                issues,
                created: std::sync::Mutex::new(Vec::new()),
            }
        }
    }

    #[async_trait::async_trait]
    impl ForgeClient for MockForgeClient {
        fn kind(&self) -> ForgeKind {
            ForgeKind::Forgejo
        }
        fn endpoint(&self) -> &ForgeEndpoint {
            Box::leak(Box::new(ForgeEndpoint {
                id: "mock".into(),
                kind: ForgeKind::Forgejo,
                base_url: "http://mock".into(),
                token_secret: None,
            }))
        }
        async fn list_issues(
            &self,
            _: &str,
            _: &str,
            _: &ListOpts,
        ) -> ForgeResult<Vec<ForgeIssue>> {
            Ok(self.issues.clone())
        }
        async fn get_issue(&self, _: &str, _: &str, number: u64) -> ForgeResult<ForgeIssue> {
            self.issues
                .iter()
                .find(|i| i.number == number)
                .cloned()
                .ok_or_else(|| ForgeError::NotFound(format!("issue {number}")))
        }
        async fn create_issue(
            &self,
            _: &str,
            _: &str,
            issue: &CreateIssue,
        ) -> ForgeResult<ForgeIssue> {
            self.created.lock().unwrap().push(issue.clone());
            Ok(ForgeIssue {
                number: 99,
                title: issue.title.clone(),
                body: issue.body.clone(),
                state: IssueState::Open,
                labels: issue.labels.clone(),
                milestone: None,
                assignees: Vec::new(),
                created_at: Utc::now(),
                updated_at: Utc::now(),
                closed_at: None,
                url: "http://mock/issues/99".into(),
            })
        }
        async fn update_issue(
            &self,
            _: &str,
            _: &str,
            number: u64,
            update: &UpdateIssue,
        ) -> ForgeResult<ForgeIssue> {
            let mut issue = self
                .issues
                .iter()
                .find(|i| i.number == number)
                .cloned()
                .ok_or_else(|| ForgeError::NotFound(format!("issue {number}")))?;
            if let Some(ref t) = update.title {
                issue.title = t.clone();
            }
            if let Some(ref b) = update.body {
                issue.body = b.clone();
            }
            if let Some(s) = &update.state {
                issue.state = *s;
            }
            Ok(issue)
        }
        async fn list_labels(&self, _: &str, _: &str) -> ForgeResult<Vec<ForgeLabel>> {
            Ok(vec![])
        }
        async fn list_milestones(&self, _: &str, _: &str) -> ForgeResult<Vec<ForgeMilestone>> {
            Ok(vec![])
        }
        async fn list_repos(&self, _: &str) -> ForgeResult<Vec<ForgeRepo>> {
            Ok(vec![])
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

    fn sample_issue(number: u64, title: &str) -> ForgeIssue {
        ForgeIssue {
            number,
            title: title.into(),
            body: format!("Body for #{number}"),
            state: IssueState::Open,
            labels: vec!["bug".into()],
            milestone: None,
            assignees: vec![],
            created_at: Utc::now(),
            updated_at: Utc::now(),
            closed_at: None,
            url: format!("http://mock/issues/{number}"),
        }
    }

    fn sample_binding() -> RepoBinding {
        RepoBinding::new("org", "repo")
    }

    #[tokio::test]
    async fn pull_creates_ops_for_new_issues() {
        let client =
            MockForgeClient::new(vec![sample_issue(1, "First"), sample_issue(2, "Second")]);
        let engine = SyncEngine::new(&client);

        let ops = engine.pull_issues(&sample_binding(), &[]).await.unwrap();
        assert_eq!(ops.len(), 2);
        assert!(matches!(&ops[0], SyncOp::CreateLocal { issue, .. } if issue.title == "First"));
    }

    #[tokio::test]
    async fn pull_detects_changed_issues() {
        let client = MockForgeClient::new(vec![sample_issue(1, "Updated")]);
        let engine = SyncEngine::new(&client);

        let map = IssueMap {
            local_id: Uuid::new_v4(),
            board_id: Uuid::new_v4(),
            forge_org: "org".into(),
            forge_repo: "repo".into(),
            forge_issue_number: 1,
            last_synced: Utc::now(),
            last_hash: Some("old_hash".into()),
            forge_url: Some("http://mock/issues/1".into()),
        };

        let ops = engine.pull_issues(&sample_binding(), &[map]).await.unwrap();
        assert_eq!(ops.len(), 1);
        assert!(matches!(&ops[0], SyncOp::UpdateLocal { .. }));
    }

    #[tokio::test]
    async fn pull_skips_unchanged() {
        let issue = sample_issue(1, "Same");
        let hash = issue_hash(&issue);

        let client = MockForgeClient::new(vec![issue]);
        let engine = SyncEngine::new(&client);

        let map = IssueMap {
            local_id: Uuid::new_v4(),
            board_id: Uuid::new_v4(),
            forge_org: "org".into(),
            forge_repo: "repo".into(),
            forge_issue_number: 1,
            last_synced: Utc::now(),
            last_hash: Some(hash),
            forge_url: Some("http://mock/issues/1".into()),
        };

        let ops = engine.pull_issues(&sample_binding(), &[map]).await.unwrap();
        assert_eq!(ops.len(), 0);
    }

    #[tokio::test]
    async fn push_creates_remote_issues() {
        let client = MockForgeClient::new(vec![]);
        let engine = SyncEngine::new(&client);

        let items = vec![(
            Uuid::new_v4(),
            "New feature".into(),
            "Description".into(),
            IssueState::Open,
            vec!["feature".into()],
        )];

        let ops = engine
            .push_changes(&sample_binding(), &[], &items)
            .await
            .unwrap();
        assert_eq!(ops.len(), 1);
        assert!(matches!(
            &ops[0],
            SyncOp::CreatedRemote {
                issue_number: 99,
                ..
            }
        ));
    }

    #[test]
    fn content_hash_deterministic() {
        let h1 = content_hash("t", "b", "open", &["bug".into()]);
        let h2 = content_hash("t", "b", "open", &["bug".into()]);
        assert_eq!(h1, h2);
    }

    #[test]
    fn content_hash_changes_on_diff() {
        let h1 = content_hash("t", "b", "open", &[]);
        let h2 = content_hash("t", "b", "closed", &[]);
        assert_ne!(h1, h2);
    }
}
