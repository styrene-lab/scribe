//! Repo mirror coordination — manage git mirrors between forges.
//!
//! This module coordinates repo mirroring at the application level.
//! Git operations use `git2`; this module does not depend on a task-file store.
//! Forgejo's built-in mirror feature handles the git-level sync;
//! this module manages the higher-level coordination.

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::forge::ForgeClient;

/// Mirror configuration between two forge endpoints.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorConfig {
    /// Source forge identifier.
    pub source_forge_id: String,
    /// Source org/repo.
    pub source_org: String,
    pub source_repo: String,

    /// Destination forge identifier.
    pub dest_forge_id: String,
    /// Destination org/repo.
    pub dest_org: String,
    pub dest_repo: String,

    /// Mirror direction.
    pub direction: MirrorDirection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MirrorDirection {
    /// Source → Destination only.
    Push,
    /// Destination → Source only.
    Pull,
    /// Bidirectional (requires conflict policy).
    Bidirectional,
}

/// Ensure a mirror target repo exists on the destination forge.
pub async fn ensure_mirror_repo(
    dest_client: &dyn ForgeClient,
    config: &MirrorConfig,
) -> Result<()> {
    let repos = dest_client.list_repos(&config.dest_org).await?;
    if repos.iter().any(|r| r.name == config.dest_repo) {
        return Ok(());
    }

    dest_client
        .create_repo(
            &config.dest_org,
            &crate::forge::CreateRepo {
                name: config.dest_repo.clone(),
                description: format!(
                    "Mirror of {}/{} from {}",
                    config.source_org, config.source_repo, config.source_forge_id
                ),
                private: false,
                default_branch: None,
            },
        )
        .await?;

    Ok(())
}
