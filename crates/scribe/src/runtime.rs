//! Scribe runtime — top-level coordinator that the extension binary holds.
//!
//! Bundles config loading, forge client construction, sync store access,
//! and provides the high-level operations that map to extension tool calls.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use chrono::Utc;
use serde_json::{Value, json};
use tracing::info;
use styrene_secrets::ExposeSecret;
use zeroize::Zeroizing;

use crate::auth::token_store::TokenSource;
use crate::auth::TokenStore;
use crate::clients::forgejo::ForgejoForgeClient;
use crate::clients::github::GitHubForgeClient;
use crate::forge::{
    CreateIssue, ForgeClient, ForgeEndpoint, ForgeKind, IssueState, ListOpts,
};
use crate::store::{ScribeConfig, SyncStore};
use crate::sync::{IssueMap, SyncEngine, SyncOp};

/// Known secret names that scribe accepts via bootstrap_secrets.
/// Any keys not in this list are dropped with a warning.
const ACCEPTED_SECRETS: &[&str] = &[
    "GITHUB_TOKEN",
    "SCRIBE_GITHUB_CLIENT_ID",
    "FORGEJO_TOKEN",
];

/// The scribe runtime — holds config, sync store, and provides tool operations.
pub struct ScribeRuntime {
    config: ScribeConfig,
    config_path: PathBuf,
    store: SyncStore,
    token_store: TokenStore,
    /// Secrets injected by omegon via bootstrap_secrets RPC.
    /// These take priority over all other token sources.
    /// Values are zeroized on drop to prevent lingering in freed memory.
    bootstrapped_secrets: std::collections::HashMap<String, Zeroizing<String>>,
    /// Whether running as an omegon extension (env fallback disabled).
    extension_mode: bool,
}

impl ScribeRuntime {
    /// Initialize from a data directory.
    ///
    /// Looks for `scribe.toml` config and `sync.db` in the given directory.
    /// Creates defaults if they don't exist.
    pub fn open(data_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(data_dir)?;

        let config_path = data_dir.join("scribe.toml");
        let config = ScribeConfig::load(&config_path)?;

        let db_path = data_dir.join("sync.db");
        let store = SyncStore::open(&db_path)?;

        let token_store = TokenStore::new(&data_dir.join("tokens.json"));

        Ok(Self {
            config,
            config_path,
            store,
            token_store,
            bootstrapped_secrets: std::collections::HashMap::new(),
            extension_mode: false,
        })
    }

    /// Resolve the data directory from environment or default.
    pub fn default_data_dir() -> PathBuf {
        if let Ok(dir) = std::env::var("SCRIBE_DATA_DIR") {
            PathBuf::from(dir)
        } else if let Some(home) = dirs::home_dir() {
            home.join(".scribe")
        } else {
            PathBuf::from(".scribe")
        }
    }

    /// Reload config from disk.
    pub fn reload_config(&mut self) -> Result<()> {
        self.config = ScribeConfig::load(&self.config_path)?;
        Ok(())
    }

    /// Accept secrets delivered by omegon via bootstrap_secrets RPC.
    ///
    /// These are resolved by omegon's SecretsManager (keyring, env, vault, etc.)
    /// and delivered over the pipe — never touch disk or env vars in our process.
    ///
    /// Only accepts secret names declared in ACCEPTED_SECRETS. Unknown keys are
    /// dropped with a warning to prevent secret accumulation from buggy callers.
    pub fn bootstrap_secrets(&mut self, secrets: std::collections::HashMap<String, String>) {
        let mut new_count = 0usize;
        let mut updated_count = 0usize;
        for (key, value) in secrets {
            if !ACCEPTED_SECRETS.contains(&key.as_str()) {
                tracing::warn!(key = %key, "dropping unknown bootstrapped secret");
                continue;
            }
            if self.bootstrapped_secrets.contains_key(&key) {
                updated_count += 1;
            } else {
                new_count += 1;
            }
            // Merge: overwrite existing or add new. This handles repeated calls
            // (e.g., extension restart without respawn) without losing secrets
            // that were in the first call but not the second.
            self.bootstrapped_secrets.insert(key, Zeroizing::new(value));
        }
        info!(new = new_count, updated = updated_count, "bootstrapped secrets merged");
        self.extension_mode = true;
    }

    // ── Tool implementations ────────────────────────────────────────────────

    /// Get engagement status — repos, forge connections, recent activity.
    pub fn engagement_status(&self) -> Value {
        let engagement = match self.config.active_engagement() {
            Some(e) => e,
            None => {
                return json!({
                    "status": "no active engagement",
                    "forges_configured": self.config.forges.len(),
                    "hint": "create a scribe.toml with forge endpoints and engagements"
                });
            }
        };

        let mut has_codex = false;
        let repos: Vec<Value> = engagement
            .repos
            .iter()
            .map(|r| {
                let vault_connected = r.codex_vault_root.is_some();
                if vault_connected {
                    has_codex = true;
                }
                json!({
                    "repo": r.full_name(),
                    "sync_issues": r.sync_issues,
                    "sync_prs": r.sync_prs,
                    "local_path": r.local_path,
                    "codex_vault": vault_connected,
                })
            })
            .collect();

        let mut result = json!({
            "engagement": engagement.name,
            "status": format!("{:?}", engagement.status).to_lowercase(),
            "forge": {
                "id": engagement.forge.id,
                "kind": format!("{:?}", engagement.forge.kind).to_lowercase(),
                "url": engagement.forge.base_url,
            },
            "repos": repos,
            "repo_count": repos.len(),
        });

        if !has_codex {
            let config_path = self.config_path.display().to_string();
            result["hint"] = json!(format!(
                "Synced issues are tracked in scribe's database. \
                 To also create codex task files, add codex_vault_root \
                 to your repo bindings in {config_path}."
            ));
        }

        result
    }

    /// List issues across repos in the active engagement.
    pub async fn list_issues(
        &self,
        repo_filter: Option<&str>,
        state_filter: Option<&str>,
        label_filter: &[String],
    ) -> Result<Value> {
        let engagement = self
            .config
            .active_engagement()
            .context("no active engagement")?;

        let client = self.build_client(&engagement.forge)?;

        let mut all_issues = Vec::new();

        for binding in &engagement.repos {
            if !binding.sync_issues {
                continue;
            }
            if let Some(filter) = repo_filter {
                if binding.full_name() != filter {
                    continue;
                }
            }

            let opts = ListOpts {
                state: state_filter.map(|s| {
                    if s == "closed" {
                        IssueState::Closed
                    } else {
                        IssueState::Open
                    }
                }),
                labels: label_filter.to_vec(),
                ..Default::default()
            };

            match client
                .list_issues(&binding.forge_org, &binding.forge_repo, &opts)
                .await
            {
                Ok(issues) => {
                    for issue in issues {
                        all_issues.push(json!({
                            "repo": binding.full_name(),
                            "number": issue.number,
                            "title": issue.title,
                            "state": format!("{:?}", issue.state).to_lowercase(),
                            "labels": issue.labels,
                            "assignees": issue.assignees,
                            "url": issue.url,
                            "updated_at": issue.updated_at.to_rfc3339(),
                        }));
                    }
                }
                Err(e) => {
                    all_issues.push(json!({
                        "repo": binding.full_name(),
                        "error": format!("{e:#}"),
                    }));
                }
            }
        }

        Ok(json!({
            "engagement": engagement.name,
            "issues": all_issues,
            "count": all_issues.len(),
        }))
    }

    /// Create an issue on the forge.
    pub async fn create_issue(
        &self,
        repo_name: &str,
        title: &str,
        body: &str,
        labels: &[String],
    ) -> Result<Value> {
        let engagement = self
            .config
            .active_engagement()
            .context("no active engagement")?;

        let binding = engagement
            .repos
            .iter()
            .find(|r| r.full_name() == repo_name)
            .with_context(|| format!("repo {repo_name} not in active engagement"))?;

        let client = self.build_client(&engagement.forge)?;

        let issue = client
            .create_issue(
                &binding.forge_org,
                &binding.forge_repo,
                &CreateIssue {
                    title: title.to_string(),
                    body: body.to_string(),
                    labels: labels.to_vec(),
                    milestone: None,
                    assignees: Vec::new(),
                },
            )
            .await?;

        info!(
            repo = repo_name,
            number = issue.number,
            "created issue on forge"
        );

        Ok(json!({
            "created": true,
            "repo": repo_name,
            "number": issue.number,
            "title": issue.title,
            "url": issue.url,
        }))
    }

    /// Trigger issue sync for a repo (or all repos).
    ///
    /// Pull: detects new/changed forge issues, records in sync.db.
    /// With codex feature: also writes task markdown files to vault.
    /// Backfill (codex): writes task files for existing maps missing on disk.
    /// Push (codex): pushes mapped codex task changes back to forge.
    pub async fn sync_issues(&self, repo_filter: Option<&str>) -> Result<Value> {
        let engagement = self
            .config
            .active_engagement()
            .context("no active engagement")?;

        let client = self.build_client(&engagement.forge)?;
        let engine = SyncEngine::new(client.as_ref());

        let mut results = Vec::new();

        for binding in &engagement.repos {
            if !binding.sync_issues {
                continue;
            }
            if let Some(filter) = repo_filter {
                if binding.full_name() != filter {
                    continue;
                }
            }

            let maps = self
                .store
                .get_maps(&binding.forge_org, &binding.forge_repo)?;

            let board_id = binding.stable_id();
            #[allow(unused_assignments)]
            let mut pull_count = 0usize;
            #[allow(unused_mut)]
            let mut tasks_written = 0usize;
            #[allow(unused_mut)]
            let mut backfilled = 0usize;
            #[allow(unused_mut)]
            let mut push_count = 0usize;

            // ── Pull: detect changes on forge ───────────────────────────
            match engine.pull_issues(binding, &maps).await {
                Ok(ops) => {
                    pull_count = ops.len();
                    for op in &ops {
                        match op {
                            SyncOp::CreateLocal { issue, local_id } => {
                                #[cfg(feature = "codex")]
                                if let Some(ref vp) = binding.vault_task_path() {
                                    let task = crate::mapper::issue_to_task_with_id(
                                        issue, board_id, *local_id,
                                    );
                                    if crate::codex_bridge::write_task(vp, &task).is_ok() {
                                        tasks_written += 1;
                                    }
                                }

                                // Compute hash now so the next sync doesn't trigger
                                // a redundant UpdateLocal for this issue
                                let hash = crate::sync::issue_hash(issue);
                                let map = IssueMap {
                                    local_id: *local_id,
                                    board_id,
                                    forge_org: binding.forge_org.clone(),
                                    forge_repo: binding.forge_repo.clone(),
                                    forge_issue_number: issue.number,
                                    last_synced: Utc::now(),
                                    last_hash: Some(hash),
                                    forge_url: Some(issue.url.clone()),
                                };
                                let _ = self.store.upsert_map(&map);
                            }
                            #[allow(unused_variables)]
                            SyncOp::UpdateLocal {
                                local_id,
                                issue,
                                new_hash,
                            } => {
                                #[allow(unused_mut)]
                                let mut conflict_skipped = false;

                                #[cfg(feature = "codex")]
                                if let Some(ref vp) = binding.vault_task_path() {
                                    let task = crate::mapper::issue_to_task_with_id(
                                        issue, board_id, *local_id,
                                    );
                                    let last_synced = maps
                                        .iter()
                                        .find(|m| m.forge_issue_number == issue.number)
                                        .map(|m| m.last_synced)
                                        .unwrap_or_else(Utc::now);
                                    match crate::codex_bridge::write_task_if_unchanged(vp, &task, last_synced) {
                                        Ok(Some(_)) => tasks_written += 1,
                                        Ok(None) => conflict_skipped = true,
                                        Err(e) => tracing::warn!(error = %e, "failed to write task"),
                                    }
                                }

                                if !conflict_skipped {
                                    if let Some(mut map) = maps
                                        .iter()
                                        .find(|m| m.forge_issue_number == issue.number)
                                        .cloned()
                                    {
                                        map.last_hash = Some(new_hash.clone());
                                        map.last_synced = Utc::now();
                                        let _ = self.store.upsert_map(&map);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Err(e) => {
                    results.push(json!({
                        "repo": binding.full_name(),
                        "error": format!("{e:#}"),
                        "status": "pull_failed",
                    }));
                    continue;
                }
            }

            // ── Backfill (codex only): write task files for existing maps ──
            #[cfg(feature = "codex")]
            if let Some(ref vp) = binding.vault_task_path() {
                let all_maps = self
                    .store
                    .get_maps(&binding.forge_org, &binding.forge_repo)
                    .unwrap_or_default();

                let missing: Vec<&IssueMap> = all_maps
                    .iter()
                    .filter(|m| !vp.task_file(m.local_id).exists())
                    .collect();

                if !missing.is_empty() {
                    // Fetch open issues first
                    let mut all_issues = client
                        .list_issues(
                            &binding.forge_org,
                            &binding.forge_repo,
                            &ListOpts::default(),
                        )
                        .await
                        .unwrap_or_default();

                    // Check if any missing maps point to issues not in the open set
                    let still_missing: Vec<&&IssueMap> = missing
                        .iter()
                        .filter(|m| !all_issues.iter().any(|i| i.number == m.forge_issue_number))
                        .collect();

                    // If so, also fetch closed issues (one additional API call)
                    if !still_missing.is_empty() {
                        if let Ok(closed) = client
                            .list_issues(
                                &binding.forge_org,
                                &binding.forge_repo,
                                &ListOpts {
                                    state: Some(IssueState::Closed),
                                    ..Default::default()
                                },
                            )
                            .await
                        {
                            all_issues.extend(closed);
                        }
                    }

                    for map in &missing {
                        if let Some(issue) = all_issues.iter().find(|i| i.number == map.forge_issue_number) {
                            let task = crate::mapper::issue_to_task_with_id(
                                issue, board_id, map.local_id,
                            );
                            if crate::codex_bridge::write_task(vp, &task).is_ok() {
                                let hash = crate::sync::issue_hash(issue);
                                let mut updated_map = (*map).clone();
                                updated_map.last_hash = Some(hash);
                                updated_map.last_synced = Utc::now();
                                let _ = self.store.upsert_map(&updated_map);
                                backfilled += 1;
                            }
                        }
                    }

                    if backfilled > 0 {
                        info!(
                            repo = %binding.full_name(),
                            count = backfilled,
                            "backfilled task files for existing issue maps"
                        );
                    }
                }
            }

            // ── Push (codex only): mapped task changes → forge ──────────
            #[cfg(feature = "codex")]
            if let Some(ref vp) = binding.vault_task_path() {
                let fresh_maps = self
                    .store
                    .get_maps(&binding.forge_org, &binding.forge_repo)
                    .unwrap_or_default();

                if let Ok(local_tasks) = crate::codex_bridge::read_tasks(vp) {
                    let push_items: Vec<_> = local_tasks
                        .iter()
                        .filter(|t| fresh_maps.iter().any(|m| m.local_id == t.id.0))
                        .map(|t| {
                            let state = match t.status {
                                codex_models::task::TaskStatus::Done
                                | codex_models::task::TaskStatus::Archived => IssueState::Closed,
                                _ => IssueState::Open,
                            };
                            (t.id.0, t.title.clone(), t.description.clone(), state, t.tags.clone())
                        })
                        .collect();

                    if !push_items.is_empty() {
                        if let Ok(ops) = engine
                            .push_changes(binding, &fresh_maps, &push_items)
                            .await
                        {
                            push_count = ops.len();
                            for op in &ops {
                                if let SyncOp::UpdatedRemote { local_id, new_hash, .. } = op {
                                    if let Some(mut map) = fresh_maps
                                        .iter()
                                        .find(|m| m.local_id == *local_id)
                                        .cloned()
                                    {
                                        map.last_hash = Some(new_hash.clone());
                                        map.last_synced = Utc::now();
                                        let _ = self.store.upsert_map(&map);
                                    }
                                }
                            }
                        }
                    }
                }
            }

            results.push(json!({
                "repo": binding.full_name(),
                "pull_operations": pull_count,
                "push_operations": push_count,
                "tasks_written": tasks_written,
                "backfilled": backfilled,
                "status": "synced",
            }));
        }

        Ok(json!({
            "engagement": engagement.name,
            "repos": results,
            "synced_at": Utc::now().to_rfc3339(),
        }))
    }

    /// Add a work log entry.
    pub fn log_work(&self, content: &str, category: &str) -> Result<Value> {
        let id = self.store.add_work_log(content, category)?;
        Ok(json!({
            "logged": true,
            "id": id,
            "category": category,
            "timestamp": Utc::now().to_rfc3339(),
        }))
    }

    /// Get timeline — recent work logs + forge activity.
    pub async fn timeline(
        &self,
        _repo_filter: Option<&str>,
        limit: usize,
    ) -> Result<Value> {
        // Work logs from local store
        let logs = self.store.recent_work_logs(limit)?;
        let log_entries: Vec<Value> = logs
            .iter()
            .map(|l| {
                json!({
                    "type": "work_log",
                    "id": l.id,
                    "content": l.content,
                    "category": l.category,
                    "timestamp": l.created_at,
                })
            })
            .collect();

        // TODO: interleave with recent forge activity (commits, PRs, issue updates)

        Ok(json!({
            "entries": log_entries,
            "count": log_entries.len(),
            "source": "work_logs",
        }))
    }

    /// Forge connectivity status.
    pub async fn forge_status(&self) -> Value {
        let mut statuses = Vec::new();

        for forge in &self.config.forges {
            let client = self.build_client(forge);
            let healthy = match &client {
                Ok(c) => {
                    // Health check: try to list repos for any org.
                    // A 401 means the token is bad; a 404 means the org doesn't exist
                    // but the API is reachable; any 2xx/3xx/404 means healthy.
                    match c.list_repos("_health_check").await {
                        Ok(_) => true,
                        Err(e) => {
                            let msg = format!("{e:#}");
                            // 404 = API reachable, org doesn't exist = healthy
                            // 401/403 = API reachable, auth problem = unhealthy
                            msg.contains("404")
                        }
                    }
                }
                Err(_) => false,
            };

            // Report auth status without leaking whether a specific secret exists.
            // "authenticated" means a token was resolved (from any source).
            // The LLM doesn't need to know the secret name or source.
            let authenticated = self.resolve_token(forge).is_some();

            statuses.push(json!({
                "id": forge.id,
                "kind": format!("{:?}", forge.kind).to_lowercase(),
                "url": forge.base_url,
                "healthy": healthy,
                "authenticated": authenticated,
            }));
        }

        json!({
            "forges": statuses,
            "count": statuses.len(),
        })
    }

    // ── Internal ────────────────────────────────────────────────────────────

    fn build_client(&self, endpoint: &ForgeEndpoint) -> Result<Box<dyn ForgeClient>> {
        let token = self.resolve_token(endpoint);

        if token.is_none() {
            let host = canonical_auth_host(&endpoint.base_url, endpoint.kind)
                .unwrap_or_else(|| endpoint.base_url.clone());

            // Check if there's an expired token — distinct from "never authenticated"
            let hint = if let Some(ref h) = canonical_auth_host(&endpoint.base_url, endpoint.kind) {
                if let Ok(Some(stored)) = self.token_store.get_stored_token(h) {
                    if stored.is_expired() {
                        format!(
                            "Token for {host} expired at {}. Re-authenticate: \
                             scribe-agent auth {}",
                            stored.expires_at.map(|t| t.to_rfc3339()).unwrap_or_default(),
                            match endpoint.kind {
                                ForgeKind::GitHub => "github",
                                ForgeKind::Forgejo => "forgejo",
                                ForgeKind::GitLab => "gitlab",
                            }
                        )
                    } else {
                        format!("No token for {host}. Run: scribe-agent auth github")
                    }
                } else {
                    format!(
                        "No token for {host}. Run: scribe-agent auth {} \
                         or configure {} in ~/.omegon/secrets.json",
                        match endpoint.kind {
                            ForgeKind::GitHub => "github",
                            ForgeKind::Forgejo => "forgejo",
                            ForgeKind::GitLab => "gitlab",
                        },
                        endpoint.token_secret.as_deref().unwrap_or("token"),
                    )
                }
            } else {
                format!("No token for forge '{}'", endpoint.id)
            };

            tracing::warn!(forge = %endpoint.id, "{hint}");
            // Continue without token — some operations work unauthenticated
            // (public repos). The API will return 401 if auth is actually required.
        }

        match endpoint.kind {
            ForgeKind::Forgejo => {
                Ok(Box::new(ForgejoForgeClient::new(endpoint.clone(), token)))
            }
            ForgeKind::GitHub => {
                Ok(Box::new(GitHubForgeClient::new(endpoint.clone(), token)))
            }
            ForgeKind::GitLab => {
                bail!("GitLab client not yet implemented")
            }
        }
    }

    /// Access the token store (for credential helper integration).
    pub fn token_store(&self) -> &TokenStore {
        &self.token_store
    }

    /// Resolve a token for a forge endpoint with provenance tracking.
    ///
    /// Resolution chain (first match wins):
    /// 1. Bootstrapped secrets (injected by omegon via RPC — highest trust)
    /// 2. Token store (OAuth2 cached tokens from device flow)
    /// 3. Environment variable (standalone CLI mode only — disabled in extension mode)
    fn resolve_token(&self, endpoint: &ForgeEndpoint) -> Option<String> {
        self.resolve_token_with_provenance(endpoint)
            .map(|(token, _source)| token)
    }

    /// Resolve a token and report where it came from.
    fn resolve_token_with_provenance(
        &self,
        endpoint: &ForgeEndpoint,
    ) -> Option<(String, TokenSource)> {
        let secret_name = endpoint.token_secret.as_deref()?;

        // 1. Bootstrapped secrets (from omegon)
        if let Some(token) = self.bootstrapped_secrets.get(secret_name) {
            tracing::debug!(forge = %endpoint.id, source = "bootstrap", "resolved token");
            return Some(((**token).clone(), TokenSource::Bootstrap));
        }

        // 2. Token store — try the canonical auth host for this forge kind,
        //    not the API base URL (fixes api.github.com vs github.com mismatch)
        let auth_host = canonical_auth_host(&endpoint.base_url, endpoint.kind);
        if let Some(ref host) = auth_host {
            if let Ok(Some(token)) = self.token_store.get_token(host) {
                tracing::debug!(forge = %endpoint.id, host, source = "token_store", "resolved token");
                return Some((token, TokenSource::TokenStore));
            }
        }

        // 3. Styrene secrets store / environment variable — ONLY in standalone CLI mode.
        //    In extension mode, omegon already resolved secrets via its recipe system
        //    and delivered them via bootstrap_secrets. Falling through to env here
        //    would bypass omegon's security model (env_clear, redaction, audit).
        if !self.extension_mode {
            // Dotted key for the secrets store (e.g. "forge.github.token"),
            // with the raw secret name as env var fallback (e.g. "GITHUB_TOKEN").
            let store_key = format!(
                "forge.{}.token",
                endpoint.id.to_lowercase().replace(' ', "-")
            );
            if let Ok(val) = styrene_secrets::resolve_or_env(&store_key, secret_name) {
                let token = String::from_utf8_lossy(val.expose_secret()).into_owned();
                tracing::debug!(forge = %endpoint.id, source = "secrets", "resolved token");
                return Some((token, TokenSource::Environment));
            }
        }

        tracing::debug!(forge = %endpoint.id, "no token resolved");
        None
    }
}

/// Map a forge API URL to its canonical auth host for token store lookups.
///
/// Handles the mismatch between API base URLs and auth domains:
///   - "https://api.github.com" → "github.com"
///   - "https://forgejo.local:3000" → "forgejo.local:3000"
///   - "https://gitlab.com" → "gitlab.com"
fn canonical_auth_host(base_url: &str, kind: ForgeKind) -> Option<String> {
    let stripped = base_url
        .strip_prefix("https://")
        .or_else(|| base_url.strip_prefix("http://"))?;
    let raw_host = stripped.split('/').next()?;

    match kind {
        ForgeKind::GitHub => {
            // GitHub's API is at api.github.com but tokens are stored under github.com
            if raw_host == "api.github.com" {
                Some("github.com".to_string())
            } else {
                Some(raw_host.to_string())
            }
        }
        _ => Some(raw_host.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_auth_host_github() {
        assert_eq!(
            canonical_auth_host("https://api.github.com", ForgeKind::GitHub),
            Some("github.com".into())
        );
        assert_eq!(
            canonical_auth_host("https://github.com", ForgeKind::GitHub),
            Some("github.com".into())
        );
    }

    #[test]
    fn canonical_auth_host_forgejo() {
        assert_eq!(
            canonical_auth_host("http://localhost:3000", ForgeKind::Forgejo),
            Some("localhost:3000".into())
        );
        assert_eq!(
            canonical_auth_host("https://forge.example.com/api/v1", ForgeKind::Forgejo),
            Some("forge.example.com".into())
        );
    }

    #[test]
    fn accepted_secrets_filter() {
        let mut secrets = std::collections::HashMap::new();
        secrets.insert("GITHUB_TOKEN".into(), "ghp_test".into());
        secrets.insert("ANTHROPIC_API_KEY".into(), "sk-ant-should-be-dropped".into());
        secrets.insert("FORGEJO_TOKEN".into(), "fgt_test".into());

        // Simulate bootstrap
        let dir = tempfile::tempdir().unwrap();
        let mut rt = ScribeRuntime::open(dir.path()).unwrap();
        rt.bootstrap_secrets(secrets);

        assert_eq!(rt.bootstrapped_secrets.len(), 2);
        assert!(rt.bootstrapped_secrets.contains_key("GITHUB_TOKEN"));
        assert!(rt.bootstrapped_secrets.contains_key("FORGEJO_TOKEN"));
        assert!(!rt.bootstrapped_secrets.contains_key("ANTHROPIC_API_KEY"));
        assert!(rt.extension_mode);
    }

    #[test]
    fn extension_mode_blocks_env_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let mut rt = ScribeRuntime::open(dir.path()).unwrap();

        // Set extension mode without any bootstrapped tokens
        rt.extension_mode = true;

        let endpoint = ForgeEndpoint {
            id: "test".into(),
            kind: ForgeKind::GitHub,
            base_url: "https://api.github.com".into(),
            token_secret: Some("GITHUB_TOKEN".into()),
        };

        // Even if GITHUB_TOKEN is in env, extension mode should not use it
        // (we can't easily set env in tests, but we verify the path returns None)
        let result = rt.resolve_token(&endpoint);
        assert!(result.is_none());
    }
}
