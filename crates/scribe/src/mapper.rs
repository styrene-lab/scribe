//! Issue ↔ Task field mapping — converts between forge issues and codex tasks.
//!
//! Uses `codex_models::task::Task` directly as the canonical task type.
//! No intermediate PortableTask — scribe speaks codex natively.

use chrono::{DateTime, Utc};
use codex_models::task::{BoardId, Task, TaskId, TaskStatus};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::forge::{CreateIssue, ForgeIssue, ForgeKind, IssueState, UpdateIssue};

// ── Sync tracking ───────────────────────────────────────────────────────────

/// Tracks the mapping between a codex task and a forge issue.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IssueTaskMap {
    pub codex_task_id: Uuid,
    pub codex_board_id: Uuid,
    pub forge_kind: ForgeKind,
    pub forge_org: String,
    pub forge_repo: String,
    pub forge_issue_number: u64,
    pub last_synced: DateTime<Utc>,
    pub sync_direction: SyncDirection,
    /// Content hash at last sync — used for change detection.
    pub last_hash: Option<String>,
    /// Forge issue URL — provenance tracking.
    pub forge_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncDirection {
    /// Codex is authoritative — changes push to forge.
    CodexToForge,
    /// Forge is authoritative — changes pull to codex.
    ForgeToCodex,
    /// Bidirectional — last-write-wins with conflict detection.
    Bidirectional,
}

// ── Mapping functions ───────────────────────────────────────────────────────

/// Map a forge issue to a new codex task.
pub fn issue_to_task(issue: &ForgeIssue, board_id: Uuid) -> Task {
    issue_to_task_with_id(issue, board_id, Uuid::new_v4())
}

/// Map a forge issue to a codex task with a specific ID.
///
/// Used for updates — preserves the existing task ID so the file on disk
/// is overwritten in place rather than creating an orphan.
pub fn issue_to_task_with_id(issue: &ForgeIssue, board_id: Uuid, task_id: Uuid) -> Task {
    let column = match issue.state {
        IssueState::Open => "Backlog",
        IssueState::Closed => "Done",
    };

    let mut task = Task::new(BoardId(board_id), column, &issue.title);
    task.id = TaskId(task_id);
    task.description = issue.body.clone();
    task.tags = issue.labels.clone();
    task.external_refs = vec![issue.url.clone()];
    task.created_at = issue.created_at;
    task.updated_at = issue.updated_at;
    task.status = match issue.state {
        IssueState::Open => TaskStatus::Todo,
        IssueState::Closed => TaskStatus::Done,
    };
    task
}

/// Map a codex task to a forge issue creation request.
pub fn task_to_create_issue(task: &Task) -> CreateIssue {
    CreateIssue {
        title: task.title.clone(),
        body: task.description.clone(),
        labels: task.tags.clone(),
        milestone: None,
        assignees: Vec::new(),
    }
}

/// Map changes in a codex task to a forge issue update request.
pub fn task_to_update_issue(task: &Task) -> UpdateIssue {
    let state = match task.status {
        TaskStatus::Done | TaskStatus::Archived => Some(IssueState::Closed),
        _ => Some(IssueState::Open),
    };

    UpdateIssue {
        title: Some(task.title.clone()),
        body: Some(task.description.clone()),
        state,
        labels: Some(task.tags.clone()),
        ..Default::default()
    }
}

/// Check if a task has forge provenance (was synced from a forge).
pub fn has_forge_provenance(task: &Task) -> bool {
    task.external_refs.iter().any(|r| {
        r.starts_with("https://github.com/")
            || r.starts_with("https://gitlab.com/")
            || r.contains("/issues/")
            || r.contains("/pulls/")
    })
}

/// Get the forge URL from a task's external refs (first forge-like URL).
pub fn forge_url(task: &Task) -> Option<&str> {
    task.external_refs.iter().find_map(|r| {
        if r.contains("/issues/") || r.contains("/pulls/") {
            Some(r.as_str())
        } else {
            None
        }
    })
}

/// Compute a content hash for change detection.
pub fn content_hash(title: &str, body: &str, state: &str, labels: &[String]) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    title.hash(&mut hasher);
    body.hash(&mut hasher);
    state.hash(&mut hasher);
    labels.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_issue() -> ForgeIssue {
        ForgeIssue {
            number: 42,
            title: "Fix login bug".into(),
            body: "Users can't log in on Safari".into(),
            state: IssueState::Open,
            labels: vec!["bug".into(), "auth".into()],
            milestone: Some("v1.0".into()),
            assignees: vec!["alice".into()],
            created_at: Utc::now(),
            updated_at: Utc::now(),
            closed_at: None,
            url: "https://forgejo.local/org/repo/issues/42".into(),
        }
    }

    #[test]
    fn issue_to_task_maps_fields() {
        let issue = sample_issue();
        let board_id = Uuid::new_v4();
        let task = issue_to_task(&issue, board_id);

        assert_eq!(task.title, "Fix login bug");
        assert_eq!(task.column, "Backlog");
        assert_eq!(task.tags, vec!["bug", "auth"]);
        assert_eq!(task.board_id.0, board_id);
        assert_eq!(task.description, "Users can't log in on Safari");
        assert_eq!(task.external_refs, vec!["https://forgejo.local/org/repo/issues/42"]);
    }

    #[test]
    fn closed_issue_maps_to_done() {
        let mut issue = sample_issue();
        issue.state = IssueState::Closed;
        let task = issue_to_task(&issue, Uuid::new_v4());
        assert_eq!(task.column, "Done");
        assert_eq!(task.status, TaskStatus::Done);
    }

    #[test]
    fn task_to_create_issue_maps_fields() {
        let task = Task::new(BoardId(Uuid::new_v4()), "Backlog", "Add dark mode");

        let create = task_to_create_issue(&task);
        assert_eq!(create.title, "Add dark mode");
    }

    #[test]
    fn task_to_update_issue_done_closes() {
        let mut task = Task::new(BoardId(Uuid::new_v4()), "Done", "Done task");
        task.status = TaskStatus::Done;

        let update = task_to_update_issue(&task);
        assert_eq!(update.state, Some(IssueState::Closed));
    }

    #[test]
    fn forge_provenance_detection() {
        let mut task = Task::new(BoardId(Uuid::new_v4()), "Backlog", "Test");
        assert!(!has_forge_provenance(&task));

        task.external_refs = vec!["https://github.com/org/repo/issues/1".into()];
        assert!(has_forge_provenance(&task));
    }

    #[test]
    fn content_hash_is_deterministic() {
        let h1 = content_hash("title", "body", "open", &["bug".into()]);
        let h2 = content_hash("title", "body", "open", &["bug".into()]);
        assert_eq!(h1, h2);
    }

    #[test]
    fn content_hash_changes_on_diff() {
        let h1 = content_hash("title", "body", "open", &["bug".into()]);
        let h2 = content_hash("title", "body", "closed", &["bug".into()]);
        assert_ne!(h1, h2);
    }
}
