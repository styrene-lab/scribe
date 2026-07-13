//! Engagement model — partnerships, engagements, work streams, repo bindings.
//!
//! An engagement is a bounded work effort (project, sprint, client contract)
//! that spans one or more repos on one or more forges. Engagements group into
//! partnerships for long-running relationships.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::forge::{ForgeEndpoint, ForgeKind};

// ── Partnership ─────────────────────────────────────────────────────────────

/// A partnership groups related engagements (e.g., a client, a product line).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Partnership {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub engagements: Vec<Uuid>,
    pub created_at: DateTime<Utc>,
}

impl Partnership {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            description: None,
            engagements: Vec::new(),
            created_at: Utc::now(),
        }
    }
}

// ── Engagement ──────────────────────────────────────────────────────────────

/// A bounded work effort spanning one or more repos.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Engagement {
    pub id: Uuid,
    pub partnership_id: Option<Uuid>,
    pub name: String,
    pub description: Option<String>,
    pub repos: Vec<RepoBinding>,
    pub forge: ForgeEndpoint,
    pub status: EngagementStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngagementStatus {
    Active,
    Paused,
    Completed,
    Archived,
}

impl Engagement {
    pub fn new(name: impl Into<String>, forge: ForgeEndpoint) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            partnership_id: None,
            name: name.into(),
            description: None,
            repos: Vec::new(),
            forge,
            status: EngagementStatus::Active,
            created_at: now,
            updated_at: now,
        }
    }

    pub fn is_active(&self) -> bool {
        self.status == EngagementStatus::Active
    }
}

// ── Repo binding ────────────────────────────────────────────────────────────

/// Binds a forge repository to an engagement.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoBinding {
    /// Forge org/owner.
    pub forge_org: String,
    /// Forge repo name.
    pub forge_repo: String,
    /// Local clone path on disk, used only by explicit local operations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_path: Option<PathBuf>,
    /// Observe issues from this repository.
    #[serde(default = "default_true")]
    pub sync_issues: bool,
    /// Observe pull requests.
    #[serde(default)]
    pub sync_prs: bool,
    /// Override forge kind (if different from the engagement's default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forge_kind_override: Option<ForgeKind>,
}

fn default_true() -> bool {
    true
}

impl RepoBinding {
    pub fn new(org: impl Into<String>, repo: impl Into<String>) -> Self {
        Self {
            forge_org: org.into(),
            forge_repo: repo.into(),
            local_path: None,
            sync_issues: true,
            sync_prs: false,
            forge_kind_override: None,
        }
    }

    /// Full "org/repo" identifier.
    pub fn full_name(&self) -> String {
        format!("{}/{}", self.forge_org, self.forge_repo)
    }

    /// Derive a stable, deterministic UUID from the repo binding.
    pub fn stable_id(&self) -> Uuid {
        Uuid::new_v5(&Uuid::NAMESPACE_URL, self.full_name().as_bytes())
    }
}
