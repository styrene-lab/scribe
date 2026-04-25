//! Codex vault bridge — read/write codex tasks as markdown files.
//!
//! Uses `codex_models::task_file` for serialization (single source of truth).
//! This module handles file I/O and vault path resolution only.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use codex_models::task::Task;
use codex_models::task_file;
use uuid::Uuid;

// ── Vault location ──────────────────────────────────────────────────────────

/// Describes where a codex vault's project tasks live on disk.
#[derive(Debug, Clone)]
pub struct VaultTaskPath {
    /// Absolute path to the vault root.
    pub vault_root: PathBuf,
    /// Project sub-path within the vault (e.g., ".codex/projects/my-project").
    pub project_sub_path: PathBuf,
    /// Project UUID.
    pub project_id: Uuid,
}

impl VaultTaskPath {
    /// Absolute path to the tasks directory.
    pub fn tasks_dir(&self) -> PathBuf {
        self.vault_root
            .join(&self.project_sub_path)
            .join("tasks")
    }

    /// Absolute path for a specific task file.
    pub fn task_file(&self, task_id: Uuid) -> PathBuf {
        self.tasks_dir().join(format!("{task_id}.md"))
    }
}

// ── Write tasks ─────────────────────────────────────────────────────────────

/// Write a codex Task as a markdown file in the vault.
pub fn write_task(vault: &VaultTaskPath, task: &Task) -> Result<PathBuf> {
    let dir = vault.tasks_dir();
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("failed to create tasks dir: {}", dir.display()))?;

    let md = task_file::serialize_task_to_markdown(task, &vault.project_id);
    let path = vault.task_file(task.id.0);

    std::fs::write(&path, &md)
        .with_context(|| format!("failed to write task file: {}", path.display()))?;

    Ok(path)
}

/// Write a task file, but only if the file doesn't exist or hasn't been
/// modified since `last_synced`. This prevents overwriting manual edits
/// made in codex by the user.
///
/// Returns Ok(Some(path)) if written, Ok(None) if skipped due to conflict.
pub fn write_task_if_unchanged(
    vault: &VaultTaskPath,
    task: &Task,
    last_synced: chrono::DateTime<chrono::Utc>,
) -> Result<Option<PathBuf>> {
    let path = vault.task_file(task.id.0);

    if path.exists() {
        // Check if the file was modified after the last sync
        if let Ok(metadata) = std::fs::metadata(&path) {
            if let Ok(modified) = metadata.modified() {
                let modified_dt: chrono::DateTime<chrono::Utc> = modified.into();
                if modified_dt > last_synced {
                    tracing::info!(
                        path = %path.display(),
                        modified = %modified_dt.to_rfc3339(),
                        last_synced = %last_synced.to_rfc3339(),
                        "skipping write — task file modified locally since last sync"
                    );
                    return Ok(None);
                }
            }
        }
    }

    write_task(vault, task).map(Some)
}

/// Write multiple tasks. Returns the paths of all written files.
pub fn write_tasks(vault: &VaultTaskPath, tasks: &[Task]) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::with_capacity(tasks.len());
    for task in tasks {
        paths.push(write_task(vault, task)?);
    }
    Ok(paths)
}

// ── Read tasks ──────────────────────────────────────────────────────────────

/// Read all task markdown files from a vault project's tasks directory.
pub fn read_tasks(vault: &VaultTaskPath) -> Result<Vec<Task>> {
    let dir = vault.tasks_dir();
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut tasks = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "md") {
            match read_task_file(&path) {
                Ok(task) => tasks.push(task),
                Err(e) => {
                    tracing::warn!(path = %path.display(), error = %e, "skipping malformed task file");
                }
            }
        }
    }

    Ok(tasks)
}

/// Read a single task markdown file.
fn read_task_file(path: &Path) -> Result<Task> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    task_file::parse_task_from_markdown(&raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use codex_models::task::{BoardId, Priority, TaskStatus};

    fn sample_task() -> Task {
        let board_id =
            BoardId(Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap());
        let mut task = Task::new(board_id, "In Progress", "Fix the parser");
        task.description = "Detailed description of the bug.".into();
        task.priority = Priority::High;
        task.status = TaskStatus::InProgress;
        task.tags = vec!["bug".into(), "parser".into()];
        task.external_refs = vec!["https://github.com/org/repo/issues/1".into()];
        task
    }

    #[test]
    fn write_and_read_task_files() {
        let dir = tempfile::tempdir().unwrap();
        let vault = VaultTaskPath {
            vault_root: dir.path().to_path_buf(),
            project_sub_path: PathBuf::from(".codex/projects/test-proj"),
            project_id: Uuid::new_v4(),
        };

        let task = sample_task();
        let task_id = task.id.0;
        let path = write_task(&vault, &task).unwrap();
        assert!(path.exists());

        let tasks = read_tasks(&vault).unwrap();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].title, "Fix the parser");
        assert_eq!(tasks[0].id.0, task_id);
        assert_eq!(tasks[0].external_refs, vec!["https://github.com/org/repo/issues/1"]);
    }

    #[test]
    fn roundtrip_preserves_all_fields() {
        let dir = tempfile::tempdir().unwrap();
        let vault = VaultTaskPath {
            vault_root: dir.path().to_path_buf(),
            project_sub_path: ".codex/projects/test".into(),
            project_id: Uuid::new_v4(),
        };

        let original = sample_task();
        write_task(&vault, &original).unwrap();
        let read_back = read_tasks(&vault).unwrap();

        assert_eq!(read_back[0].title, original.title);
        assert_eq!(read_back[0].column, original.column);
        assert_eq!(read_back[0].priority, original.priority);
        assert_eq!(read_back[0].tags, original.tags);
        assert_eq!(read_back[0].external_refs, original.external_refs);
        assert!(read_back[0].description.contains("Detailed description"));
    }

    #[test]
    fn write_task_if_unchanged_writes_new_file() {
        let dir = tempfile::tempdir().unwrap();
        let vault = VaultTaskPath {
            vault_root: dir.path().to_path_buf(),
            project_sub_path: ".codex/projects/test".into(),
            project_id: Uuid::new_v4(),
        };
        let task = sample_task();
        let last_synced = chrono::Utc::now();

        // File doesn't exist — should write
        let result = write_task_if_unchanged(&vault, &task, last_synced).unwrap();
        assert!(result.is_some());
        assert!(vault.task_file(task.id.0).exists());
    }

    #[test]
    fn write_task_if_unchanged_overwrites_unmodified() {
        let dir = tempfile::tempdir().unwrap();
        let vault = VaultTaskPath {
            vault_root: dir.path().to_path_buf(),
            project_sub_path: ".codex/projects/test".into(),
            project_id: Uuid::new_v4(),
        };
        let task = sample_task();

        // Write initial file
        write_task(&vault, &task).unwrap();

        // Sync happened after the file was written
        std::thread::sleep(std::time::Duration::from_millis(50));
        let last_synced = chrono::Utc::now();

        // File hasn't been modified since sync — should overwrite
        let mut updated_task = task.clone();
        updated_task.title = "Updated title".into();
        let result = write_task_if_unchanged(&vault, &updated_task, last_synced).unwrap();
        assert!(result.is_some());
    }

    #[test]
    fn write_task_if_unchanged_skips_locally_modified() {
        let dir = tempfile::tempdir().unwrap();
        let vault = VaultTaskPath {
            vault_root: dir.path().to_path_buf(),
            project_sub_path: ".codex/projects/test".into(),
            project_id: Uuid::new_v4(),
        };
        let task = sample_task();

        // Simulate: last sync was in the past
        let last_synced = chrono::Utc::now() - chrono::Duration::seconds(60);

        // Write a file "now" — its mtime will be after last_synced
        write_task(&vault, &task).unwrap();

        // Try to overwrite — should be skipped because file is newer than sync
        let mut updated_task = task.clone();
        updated_task.title = "Forge update".into();
        let result = write_task_if_unchanged(&vault, &updated_task, last_synced).unwrap();
        assert!(result.is_none(), "should skip — file modified after last sync");

        // Verify original content preserved
        let read_back = read_tasks(&vault).unwrap();
        assert_eq!(read_back[0].title, "Fix the parser", "original title should be preserved");
    }

    #[test]
    fn backfill_detects_missing_files() {
        let dir = tempfile::tempdir().unwrap();
        let vault = VaultTaskPath {
            vault_root: dir.path().to_path_buf(),
            project_sub_path: ".codex/projects/test".into(),
            project_id: Uuid::new_v4(),
        };

        let task1 = sample_task();
        let task2 = {
            let mut t = sample_task();
            t.id = codex_models::task::TaskId(Uuid::new_v4());
            t.title = "Second task".into();
            t
        };

        // Write only task1
        write_task(&vault, &task1).unwrap();

        // task1's file exists, task2's doesn't
        assert!(vault.task_file(task1.id.0).exists());
        assert!(!vault.task_file(task2.id.0).exists());

        // Write task2 (simulating backfill)
        write_task(&vault, &task2).unwrap();
        assert!(vault.task_file(task2.id.0).exists());

        // Both tasks readable
        let tasks = read_tasks(&vault).unwrap();
        assert_eq!(tasks.len(), 2);
    }
}
