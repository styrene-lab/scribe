//! PostgreSQL schema migrations for the long-lived Scribe authority.

use tokio_postgres::{Client, Transaction};

pub const MIGRATION_LOCK_KEY: i64 = 0x5343_5249_4245;

#[derive(Debug, Clone, Copy)]
pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub minimum_app_version: &'static str,
    pub rollback_safe: bool,
    pub sql: &'static str,
}

pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "initial_authority",
        minimum_app_version: env!("CARGO_PKG_VERSION"),
        rollback_safe: false,
        sql: include_str!("../migrations/0001_initial_authority.sql"),
    },
    Migration {
        version: 2,
        name: "work_command_audit",
        minimum_app_version: env!("CARGO_PKG_VERSION"),
        rollback_safe: false,
        sql: include_str!("../migrations/0002_work_command_audit.sql"),
    },
];

#[derive(Debug, thiserror::Error)]
pub enum MigrationError {
    #[error("database error: {0}")]
    Database(#[from] tokio_postgres::Error),
    #[error("database schema version {database} is newer than supported version {supported}")]
    SchemaTooNew { database: i64, supported: i64 },
}

pub type Result<T> = std::result::Result<T, MigrationError>;

pub fn latest_version() -> i64 {
    MIGRATIONS.last().map_or(0, |migration| migration.version)
}

pub async fn migrate(client: &mut Client) -> Result<i64> {
    client
        .execute("SELECT pg_advisory_lock($1)", &[&MIGRATION_LOCK_KEY])
        .await?;

    let result = migrate_locked(client).await;
    let unlock_result = client
        .execute("SELECT pg_advisory_unlock($1)", &[&MIGRATION_LOCK_KEY])
        .await;

    match (result, unlock_result) {
        (Err(error), _) => Err(error),
        (Ok(_), Err(error)) => Err(error.into()),
        (Ok(version), Ok(_)) => Ok(version),
    }
}

async fn migrate_locked(client: &mut Client) -> Result<i64> {
    ensure_migration_table(client).await?;
    let current = current_version(client).await?;
    let supported = latest_version();
    if current > supported {
        return Err(MigrationError::SchemaTooNew {
            database: current,
            supported,
        });
    }

    for migration in MIGRATIONS
        .iter()
        .filter(|migration| migration.version > current)
    {
        apply_migration(client, migration).await?;
    }

    current_version(client).await
}

async fn ensure_migration_table(client: &Client) -> Result<()> {
    client
        .batch_execute(
            "CREATE TABLE IF NOT EXISTS scribe_schema_migrations (\n\
                version BIGINT PRIMARY KEY,\n\
                name TEXT NOT NULL UNIQUE,\n\
                minimum_app_version TEXT NOT NULL,\n\
                rollback_safe BOOLEAN NOT NULL,\n\
                applied_at TIMESTAMPTZ NOT NULL DEFAULT now()\n\
            )",
        )
        .await?;
    Ok(())
}

pub async fn current_version<C>(client: &C) -> Result<i64>
where
    C: tokio_postgres::GenericClient + Sync,
{
    let row = client
        .query_one(
            "SELECT COALESCE(MAX(version), 0)::BIGINT FROM scribe_schema_migrations",
            &[],
        )
        .await?;
    Ok(row.get(0))
}

async fn apply_migration(client: &mut Client, migration: &Migration) -> Result<()> {
    let transaction = client.transaction().await?;
    execute_migration(&transaction, migration).await?;
    transaction.commit().await?;
    Ok(())
}

async fn execute_migration(transaction: &Transaction<'_>, migration: &Migration) -> Result<()> {
    transaction.batch_execute(migration.sql).await?;
    transaction
        .execute(
            "INSERT INTO scribe_schema_migrations\n\
                (version, name, minimum_app_version, rollback_safe)\n\
             VALUES ($1, $2, $3, $4)",
            &[
                &migration.version,
                &migration.name,
                &migration.minimum_app_version,
                &migration.rollback_safe,
            ],
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_monotonic_and_named() {
        let mut previous = 0;
        for migration in MIGRATIONS {
            assert!(migration.version > previous);
            assert!(!migration.name.is_empty());
            assert!(!migration.minimum_app_version.is_empty());
            assert!(!migration.sql.trim().is_empty());
            previous = migration.version;
        }
        assert_eq!(latest_version(), previous);
    }

    #[test]
    fn initial_schema_has_structural_workspace_scope() {
        let sql = MIGRATIONS[0].sql;
        for table in [
            "provider_installations",
            "repository_bindings",
            "engagements",
            "forge_issue_observations",
            "current_work_items",
            "source_refresh_runs",
        ] {
            assert!(
                sql.contains(&format!("CREATE TABLE {table}")),
                "missing table {table}"
            );
        }
        assert!(sql.contains("workspace_id UUID NOT NULL"));
        assert!(sql.contains("PRIMARY KEY (workspace_id, id)"));
    }
}
