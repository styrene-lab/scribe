//! Runtime PostgreSQL adapter for the shared HTTP/MCP read use cases.

use async_trait::async_trait;
use styrene_work_model::{WorkItem, WorkspaceId};
use tokio::sync::Mutex;
use tokio_postgres::{Client, NoTls};

use crate::persistence;
use crate::projection_query::{self, ProjectionCursor, ProjectionFilter, ProjectionPage};
use crate::read_service::WorkProjectionReader;

#[derive(Clone)]
pub struct PostgresProjectionReader {
    client: std::sync::Arc<Client>,
}

impl PostgresProjectionReader {
    pub fn new(client: Client) -> Self {
        Self {
            client: std::sync::Arc::new(client),
        }
    }
}

#[async_trait]
impl WorkProjectionReader for PostgresProjectionReader {
    async fn ready(&self) -> Result<(), String> {
        let database = persistence::current_version(&*self.client)
            .await
            .map_err(|error| error.to_string())?;
        let supported = persistence::latest_version();
        if database != supported {
            return Err(format!(
                "database schema version {database} does not match supported version {supported}"
            ));
        }
        self.client
            .simple_query("SELECT 1")
            .await
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    async fn list(
        &self,
        workspace_id: &WorkspaceId,
        filter: &ProjectionFilter,
        cursor: Option<&ProjectionCursor>,
        limit: i64,
    ) -> Result<ProjectionPage, String> {
        let workspace_id = parse_uuid(workspace_id, "workspace_id")?;
        projection_query::list_work_items(&*self.client, workspace_id, filter, cursor, limit)
            .await
            .map_err(|error| error.to_string())
    }

    async fn get(
        &self,
        workspace_id: &WorkspaceId,
        work_item_id: &str,
    ) -> Result<WorkItem, String> {
        let workspace_id = parse_uuid(workspace_id, "workspace_id")?;
        let work_item_id = uuid::Uuid::parse_str(work_item_id)
            .map_err(|_| "work_item_id must be a UUID".to_owned())?;
        projection_query::get_work_item(&*self.client, workspace_id, work_item_id)
            .await
            .map_err(|error| error.to_string())
    }
}

fn parse_uuid(value: &WorkspaceId, field: &str) -> Result<uuid::Uuid, String> {
    uuid::Uuid::parse_str(value.as_str()).map_err(|_| format!("{field} must be a UUID"))
}

#[derive(Debug, thiserror::Error)]
pub enum DatabaseReadinessError {
    #[error("database connection failed: {0}")]
    Connect(#[from] tokio_postgres::Error),
    #[error("database connection task failed: {0}")]
    Connection(String),
    #[error("database migration state could not be read: {0}")]
    Migration(#[from] persistence::MigrationError),
    #[error("database schema version {database} does not match supported version {supported}")]
    SchemaMismatch { database: i64, supported: i64 },
}

/// Owns the connection task so a dropped background connection is observable.
pub struct PostgresReadRuntime {
    reader: PostgresProjectionReader,
    connection_error: std::sync::Arc<Mutex<Option<String>>>,
}

impl PostgresReadRuntime {
    pub async fn connect(database_url: &str) -> Result<Self, DatabaseReadinessError> {
        let (client, connection) = tokio_postgres::connect(database_url, NoTls).await?;
        let connection_error = std::sync::Arc::new(Mutex::new(None));
        let error_slot = std::sync::Arc::clone(&connection_error);
        tokio::spawn(async move {
            if let Err(error) = connection.await {
                *error_slot.lock().await = Some(error.to_string());
            }
        });
        Ok(Self {
            reader: PostgresProjectionReader::new(client),
            connection_error,
        })
    }

    pub fn reader(&self) -> PostgresProjectionReader {
        self.reader.clone()
    }

    pub async fn verify_ready(&self) -> Result<(), DatabaseReadinessError> {
        if let Some(error) = self.connection_error.lock().await.clone() {
            return Err(DatabaseReadinessError::Connection(error));
        }
        let database = persistence::current_version(&*self.reader.client).await?;
        let supported = persistence::latest_version();
        if database != supported {
            return Err(DatabaseReadinessError::SchemaMismatch {
                database,
                supported,
            });
        }
        self.reader.client.simple_query("SELECT 1").await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_uuid_parsing_is_explicit() {
        let valid = WorkspaceId::new("0198ff38-2dc0-7e37-b7ba-5eb5c483ae4a").unwrap();
        assert!(parse_uuid(&valid, "workspace_id").is_ok());
        let invalid = WorkspaceId::new("styrene-lab").unwrap();
        assert_eq!(
            parse_uuid(&invalid, "workspace_id").unwrap_err(),
            "workspace_id must be a UUID"
        );
    }
}
