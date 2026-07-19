//! Engagement persistence — TOML config + SQLite for sync state.
//!
//! Engagement definitions (partnerships, repos, forge endpoints) live in
//! a TOML config file. Issue-task mappings and sync state live in SQLite
//! for fast lookup and atomic updates.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::engagement::{Engagement, Partnership};
use crate::forge::ForgeEndpoint;
use crate::sync::IssueMap;

// ── Config file ─────────────────────────────────────────────────────────────

/// Top-level scribe configuration, persisted as TOML.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ScribeConfig {
    /// Forge endpoints this instance connects to.
    #[serde(default)]
    pub forges: Vec<ForgeEndpoint>,

    /// Partnerships (optional grouping).
    #[serde(default)]
    pub partnerships: Vec<Partnership>,

    /// Active engagements.
    #[serde(default)]
    pub engagements: Vec<Engagement>,
}

impl ScribeConfig {
    /// Load from a TOML file. Returns default if the file doesn't exist.
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        let config: Self = toml::from_str(&content)
            .with_context(|| format!("failed to parse {}", path.display()))?;
        Ok(config)
    }

    /// Save to a TOML file.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(self).context("failed to serialize config")?;
        std::fs::write(path, content)
            .with_context(|| format!("failed to write {}", path.display()))?;
        Ok(())
    }

    /// Find a forge endpoint by ID.
    pub fn forge(&self, id: &str) -> Option<&ForgeEndpoint> {
        self.forges.iter().find(|f| f.id == id)
    }

    /// Find an active engagement by ID.
    pub fn engagement(&self, id: Uuid) -> Option<&Engagement> {
        self.engagements.iter().find(|e| e.id == id)
    }

    /// Get the first active engagement (convenience for single-engagement setups).
    pub fn active_engagement(&self) -> Option<&Engagement> {
        self.engagements.iter().find(|e| e.is_active())
    }
}

// ── Sync state store (SQLite) ───────────────────────────────────────────────

/// Persists issue-task mappings and sync metadata in SQLite.
pub struct SyncStore {
    path: PathBuf,
}

impl SyncStore {
    /// Current schema version. Bump this when adding columns or tables.
    const SCHEMA_VERSION: u32 = 3;

    /// Open or create the sync state database.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let conn = rusqlite::Connection::open(path)
            .with_context(|| format!("failed to open sync db at {}", path.display()))?;

        // Schema versioning
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
        )?;
        let current_version: u32 = conn
            .query_row(
                "SELECT value FROM schema_meta WHERE key = 'version'",
                [],
                |row| row.get::<_, String>(0),
            )
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);

        if current_version > Self::SCHEMA_VERSION {
            anyhow::bail!(
                "sync.db schema version {} is newer than supported version {}. \
                 Upgrade scribe or delete the database.",
                current_version,
                Self::SCHEMA_VERSION
            );
        }

        // V1: initial schema (revised in v3 — forge_kind/sync_direction removed)
        if current_version < 1 {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS issue_task_map (
                    codex_task_id     TEXT NOT NULL,
                    codex_board_id    TEXT NOT NULL,
                    forge_kind        TEXT DEFAULT 'forgejo',
                    forge_org         TEXT NOT NULL,
                    forge_repo        TEXT NOT NULL,
                    forge_issue_number INTEGER NOT NULL,
                    last_synced       TEXT NOT NULL,
                    sync_direction    TEXT DEFAULT 'bidirectional',
                    last_hash         TEXT,
                    PRIMARY KEY (forge_org, forge_repo, forge_issue_number)
                );

                CREATE TABLE IF NOT EXISTS work_log (
                    id        TEXT PRIMARY KEY,
                    content   TEXT NOT NULL,
                    category  TEXT NOT NULL DEFAULT 'development',
                    created_at TEXT NOT NULL
                );",
            )
            .context("failed to create v1 schema")?;
        }

        // V2: add forge_url provenance column to issue_task_map
        if current_version < 2 {
            // SQLite ALTER TABLE ADD COLUMN is safe for existing rows (defaults to NULL)
            let _ = conn.execute_batch("ALTER TABLE issue_task_map ADD COLUMN forge_url TEXT;");
        }

        // Update version marker
        conn.execute(
            "INSERT INTO schema_meta (key, value) VALUES ('version', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            rusqlite::params![Self::SCHEMA_VERSION.to_string()],
        )?;

        Ok(Self {
            path: path.to_path_buf(),
        })
    }

    fn conn(&self) -> Result<rusqlite::Connection> {
        rusqlite::Connection::open(&self.path).context("failed to open sync db")
    }

    /// Get all mappings for a repo.
    pub fn get_maps(&self, org: &str, repo: &str) -> Result<Vec<IssueMap>> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare(
            "SELECT codex_task_id, codex_board_id, forge_org, forge_repo,
                    forge_issue_number, last_synced, last_hash, forge_url
             FROM issue_task_map
             WHERE forge_org = ?1 AND forge_repo = ?2",
        )?;

        let maps = stmt
            .query_map(rusqlite::params![org, repo], |row| {
                Ok(IssueMap {
                    local_id: row.get::<_, String>(0)?.parse().unwrap_or_default(),
                    board_id: row.get::<_, String>(1)?.parse().unwrap_or_default(),
                    forge_org: row.get(2)?,
                    forge_repo: row.get(3)?,
                    forge_issue_number: row.get::<_, i64>(4)? as u64,
                    last_synced: row
                        .get::<_, String>(5)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                    last_hash: row.get(6)?,
                    forge_url: row.get(7)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(maps)
    }

    /// Upsert a mapping.
    pub fn upsert_map(&self, map: &IssueMap) -> Result<()> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO issue_task_map
                (codex_task_id, codex_board_id, forge_org, forge_repo,
                 forge_issue_number, last_synced, last_hash, forge_url)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (forge_org, forge_repo, forge_issue_number) DO UPDATE SET
                codex_task_id = excluded.codex_task_id,
                last_synced = excluded.last_synced,
                last_hash = excluded.last_hash,
                forge_url = excluded.forge_url",
            rusqlite::params![
                map.local_id.to_string(),
                map.board_id.to_string(),
                map.forge_org,
                map.forge_repo,
                map.forge_issue_number as i64,
                map.last_synced.to_rfc3339(),
                map.last_hash,
                map.forge_url,
            ],
        )?;
        Ok(())
    }

    /// Add a work log entry.
    pub fn add_work_log(&self, content: &str, category: &str) -> Result<String> {
        let id = Uuid::new_v4().to_string();
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO work_log (id, content, category, created_at) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![id, content, category, Utc::now().to_rfc3339()],
        )?;
        Ok(id)
    }

    /// Get recent work log entries.
    pub fn recent_work_logs(&self, limit: usize) -> Result<Vec<WorkLogEntry>> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, content, category, created_at
             FROM work_log ORDER BY created_at DESC LIMIT ?1",
        )?;

        let entries = stmt
            .query_map(rusqlite::params![limit as i64], |row| {
                Ok(WorkLogEntry {
                    id: row.get(0)?,
                    content: row.get(1)?,
                    category: row.get(2)?,
                    created_at: row.get(3)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(entries)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkLogEntry {
    pub id: String,
    pub content: String,
    pub category: String,
    pub created_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::IssueMap;

    #[test]
    fn config_load_default_when_missing() {
        let config = ScribeConfig::load(Path::new("/nonexistent/path/scribe.toml")).unwrap();
        assert!(config.forges.is_empty());
        assert!(config.engagements.is_empty());
    }

    #[test]
    fn config_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scribe.toml");

        let mut config = ScribeConfig::default();
        config.forges.push(crate::forge::ForgeEndpoint {
            id: "local".into(),
            kind: crate::forge::ForgeKind::Forgejo,
            base_url: "http://localhost:3000".into(),
            token_secret: Some("FORGEJO_TOKEN".into()),
        });

        config.save(&path).unwrap();
        let loaded = ScribeConfig::load(&path).unwrap();
        assert_eq!(loaded.forges.len(), 1);
        assert_eq!(loaded.forges[0].id, "local");
    }

    #[test]
    fn sync_store_upsert_and_get() {
        let dir = tempfile::tempdir().unwrap();
        let store = SyncStore::open(&dir.path().join("sync.db")).unwrap();

        let map = IssueMap {
            local_id: Uuid::new_v4(),
            board_id: Uuid::new_v4(),
            forge_org: "styrene".into(),
            forge_repo: "omegon".into(),
            forge_issue_number: 42,
            last_synced: Utc::now(),
            last_hash: Some("abc123".into()),
            forge_url: Some("https://forgejo.local/styrene/omegon/issues/42".into()),
        };

        store.upsert_map(&map).unwrap();
        let maps = store.get_maps("styrene", "omegon").unwrap();
        assert_eq!(maps.len(), 1);
        assert_eq!(maps[0].forge_issue_number, 42);
        assert_eq!(maps[0].local_id, map.local_id);
        assert_eq!(maps[0].last_hash.as_deref(), Some("abc123"));
    }

    #[test]
    fn sync_store_upsert_updates_existing() {
        let dir = tempfile::tempdir().unwrap();
        let store = SyncStore::open(&dir.path().join("sync.db")).unwrap();

        let mut map = IssueMap {
            local_id: Uuid::new_v4(),
            board_id: Uuid::new_v4(),
            forge_org: "org".into(),
            forge_repo: "repo".into(),
            forge_issue_number: 1,
            last_synced: Utc::now(),
            last_hash: None,
            forge_url: None,
        };

        store.upsert_map(&map).unwrap();

        // Update the hash
        map.last_hash = Some("new_hash".into());
        store.upsert_map(&map).unwrap();

        let maps = store.get_maps("org", "repo").unwrap();
        assert_eq!(maps.len(), 1); // still one entry
        assert_eq!(maps[0].last_hash.as_deref(), Some("new_hash"));
    }

    #[test]
    fn work_log_add_and_retrieve() {
        let dir = tempfile::tempdir().unwrap();
        let store = SyncStore::open(&dir.path().join("sync.db")).unwrap();

        store
            .add_work_log("Implemented forge sync", "development")
            .unwrap();
        store.add_work_log("Reviewed PR #42", "review").unwrap();

        let logs = store.recent_work_logs(10).unwrap();
        assert_eq!(logs.len(), 2);
        // Most recent first
        assert_eq!(logs[0].content, "Reviewed PR #42");
        assert_eq!(logs[0].category, "review");
        assert_eq!(logs[1].content, "Implemented forge sync");
    }

    #[test]
    fn work_log_respects_limit() {
        let dir = tempfile::tempdir().unwrap();
        let store = SyncStore::open(&dir.path().join("sync.db")).unwrap();

        for i in 0..5 {
            store
                .add_work_log(&format!("Entry {i}"), "development")
                .unwrap();
        }

        let logs = store.recent_work_logs(3).unwrap();
        assert_eq!(logs.len(), 3);
    }
}
