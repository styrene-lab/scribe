//! Token store — caches forge OAuth2/API tokens on disk.
//!
//! Tokens stored as JSON with restrictive file permissions (mode 0o600).
//! File and directory permissions are set atomically at creation time.
//! Encryption at rest via StyreneIdentity's age key is a future enhancement.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Where a token was resolved from — for audit and provenance tracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenSource {
    /// Injected by omegon via bootstrap_secrets RPC.
    Bootstrap,
    /// Cached OAuth2 token from device flow.
    TokenStore,
    /// Environment variable fallback.
    Environment,
}

/// A stored token with metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredToken {
    pub token: String,
    pub token_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scopes: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl StoredToken {
    pub fn is_expired(&self) -> bool {
        if let Some(expires_at) = self.expires_at {
            Utc::now() >= expires_at
        } else {
            false
        }
    }

    /// Check whether stored scopes satisfy the requested scopes.
    /// Returns true if all requested scopes are present in the stored scopes,
    /// or if no scopes were requested, or if stored scopes are unknown.
    pub fn has_scopes(&self, requested: &[&str]) -> bool {
        if requested.is_empty() {
            return true;
        }
        match &self.scopes {
            None => true, // unknown scopes — optimistic (token may work)
            Some(stored) => {
                let stored_set: Vec<&str> = stored.split([' ', ',']).map(|s| s.trim()).collect();
                requested.iter().all(|r| stored_set.contains(r))
            }
        }
    }
}

/// On-disk token store.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct TokenFile {
    tokens: HashMap<String, StoredToken>,
}

/// Manages forge tokens on disk.
pub struct TokenStore {
    path: PathBuf,
}

impl TokenStore {
    /// Open or create a token store at the given path.
    pub fn new(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
        }
    }

    /// Default token store path.
    pub fn default_path() -> PathBuf {
        if let Ok(dir) = std::env::var("SCRIBE_DATA_DIR") {
            PathBuf::from(dir).join("tokens.json")
        } else if let Some(home) = dirs::home_dir() {
            home.join(".scribe").join("tokens.json")
        } else {
            PathBuf::from(".scribe/tokens.json")
        }
    }

    /// Get a non-expired token for a host (token store only, no env fallback).
    pub fn get_token(&self, host: &str) -> Result<Option<String>> {
        let file = self.load()?;
        match file.tokens.get(host) {
            Some(stored) if !stored.is_expired() => Ok(Some(stored.token.clone())),
            _ => Ok(None),
        }
    }

    /// Get a non-expired token with scope validation.
    pub fn get_token_with_scopes(
        &self,
        host: &str,
        required_scopes: &[&str],
    ) -> Result<Option<String>> {
        let file = self.load()?;
        match file.tokens.get(host) {
            Some(stored) if !stored.is_expired() && stored.has_scopes(required_scopes) => {
                Ok(Some(stored.token.clone()))
            }
            _ => Ok(None),
        }
    }

    /// Get the full stored token (with refresh token, expiry, etc.)
    pub fn get_stored_token(&self, host: &str) -> Result<Option<StoredToken>> {
        let file = self.load()?;
        Ok(file.tokens.get(host).cloned())
    }

    /// Store a token for a host, but only if it doesn't overwrite an OAuth token
    /// with richer metadata (refresh_token, scopes, expiry).
    pub fn store_token(&self, host: &str, token: &str) -> Result<()> {
        let mut file = self.load()?;

        // Guard: don't overwrite an OAuth token that has richer metadata
        if let Some(existing) = file.tokens.get(host) {
            if existing.refresh_token.is_some() || existing.scopes.is_some() {
                if !existing.is_expired() {
                    tracing::debug!(
                        host,
                        "skipping store — existing OAuth token has richer metadata"
                    );
                    return Ok(());
                }
            }
        }

        file.tokens.insert(
            host.to_string(),
            StoredToken {
                token: token.to_string(),
                token_type: "bearer".to_string(),
                refresh_token: None,
                expires_at: None,
                scopes: None,
                created_at: Utc::now(),
            },
        );
        self.save(&file)
    }

    /// Store a full OAuth2 token response.
    pub fn store_oauth_token(
        &self,
        host: &str,
        token: &str,
        refresh_token: Option<&str>,
        expires_in: Option<u64>,
        scopes: Option<&str>,
    ) -> Result<()> {
        let mut file = self.load()?;
        file.tokens.insert(
            host.to_string(),
            StoredToken {
                token: token.to_string(),
                token_type: "bearer".to_string(),
                refresh_token: refresh_token.map(String::from),
                expires_at: expires_in
                    .map(|secs| Utc::now() + chrono::Duration::seconds(secs as i64)),
                scopes: scopes.map(String::from),
                created_at: Utc::now(),
            },
        );
        self.save(&file)
    }

    /// Remove a token.
    pub fn remove_token(&self, host: &str) -> Result<()> {
        let mut file = self.load()?;
        file.tokens.remove(host);
        self.save(&file)
    }

    /// List all stored hosts.
    pub fn list_hosts(&self) -> Result<Vec<String>> {
        let file = self.load()?;
        Ok(file.tokens.keys().cloned().collect())
    }

    fn load(&self) -> Result<TokenFile> {
        if !self.path.exists() {
            return Ok(TokenFile::default());
        }
        let content = std::fs::read_to_string(&self.path)
            .with_context(|| format!("failed to read {}", self.path.display()))?;
        let file: TokenFile = serde_json::from_str(&content)
            .with_context(|| format!("failed to parse {}", self.path.display()))?;
        Ok(file)
    }

    fn save(&self, file: &TokenFile) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
            // Restrict directory permissions
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
            }
        }

        let content = serde_json::to_string_pretty(file)?;

        // Atomic write: write to temp file with restricted perms, then rename
        #[cfg(unix)]
        {
            use std::io::Write;
            use std::os::unix::fs::OpenOptionsExt;

            let tmp_path = self.path.with_extension("tmp");
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&tmp_path)
                .with_context(|| format!("failed to create {}", tmp_path.display()))?;
            f.write_all(content.as_bytes())?;
            f.sync_all()?;
            std::fs::rename(&tmp_path, &self.path)
                .with_context(|| "failed to atomically replace token file")?;
        }

        #[cfg(not(unix))]
        {
            std::fs::write(&self.path, &content)?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_store_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let store = TokenStore::new(&dir.path().join("tokens.json"));

        store.store_token("github.com", "ghp_abc123").unwrap();
        let token = store.get_token("github.com").unwrap();
        assert_eq!(token.as_deref(), Some("ghp_abc123"));
    }

    #[test]
    fn token_store_remove() {
        let dir = tempfile::tempdir().unwrap();
        let store = TokenStore::new(&dir.path().join("tokens.json"));

        store.store_token("github.com", "ghp_abc123").unwrap();
        store.remove_token("github.com").unwrap();
        let token = store.get_token("github.com").unwrap();
        assert!(token.is_none());
    }

    #[test]
    fn expired_token_returns_none() {
        let dir = tempfile::tempdir().unwrap();
        let store = TokenStore::new(&dir.path().join("tokens.json"));

        store
            .store_oauth_token("github.com", "ghp_old", None, Some(0), None)
            .unwrap();

        let token = store.get_token("github.com").unwrap();
        assert!(token.is_none());
    }

    #[test]
    fn no_env_fallback_in_get_token() {
        // get_token should NOT check env vars — provenance must be explicit
        let dir = tempfile::tempdir().unwrap();
        let store = TokenStore::new(&dir.path().join("tokens.json"));

        // Even if env var exists, get_token should return None for unknown hosts
        let token = store.get_token("nonexistent.host").unwrap();
        assert!(token.is_none());
    }

    #[test]
    fn store_does_not_overwrite_oauth_with_plain() {
        let dir = tempfile::tempdir().unwrap();
        let store = TokenStore::new(&dir.path().join("tokens.json"));

        // Store an OAuth token with metadata
        store
            .store_oauth_token(
                "github.com",
                "oauth_token",
                Some("refresh"),
                Some(3600),
                Some("repo"),
            )
            .unwrap();

        // Try to overwrite with a plain token
        store.store_token("github.com", "plain_pat").unwrap();

        // OAuth token should be preserved
        let token = store.get_token("github.com").unwrap();
        assert_eq!(token.as_deref(), Some("oauth_token"));
    }

    #[test]
    fn scope_checking() {
        let token = StoredToken {
            token: "ghp_test".into(),
            token_type: "bearer".into(),
            refresh_token: None,
            expires_at: None,
            scopes: Some("repo,user".into()),
            created_at: Utc::now(),
        };
        assert!(token.has_scopes(&["repo"]));
        assert!(token.has_scopes(&["repo", "user"]));
        assert!(!token.has_scopes(&["admin:org"]));
        assert!(token.has_scopes(&[])); // no requirements
    }

    #[test]
    fn scope_checking_unknown_scopes() {
        let token = StoredToken {
            token: "ghp_test".into(),
            token_type: "bearer".into(),
            refresh_token: None,
            expires_at: None,
            scopes: None, // unknown
            created_at: Utc::now(),
        };
        // Optimistic — unknown scopes satisfy any requirement
        assert!(token.has_scopes(&["repo"]));
    }

    #[cfg(unix)]
    #[test]
    fn token_file_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let store = TokenStore::new(&dir.path().join("sub").join("tokens.json"));

        store.store_token("test.host", "secret").unwrap();

        let file_perms = std::fs::metadata(&store.path).unwrap().permissions().mode();
        assert_eq!(file_perms & 0o777, 0o600, "token file should be 0600");

        let dir_perms = std::fs::metadata(dir.path().join("sub"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(dir_perms & 0o777, 0o700, "token dir should be 0700");
    }
}
