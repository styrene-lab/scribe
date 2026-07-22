//! PostgreSQL-backed manual repository refresh application service.

use std::sync::Arc;

use async_trait::async_trait;
use styrene_secrets::ExposeSecret;
use styrene_work_model::SourceId;
use tokio::sync::Mutex;
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

use crate::clients::{forgejo::ForgejoForgeClient, github::GitHubForgeClient};
use crate::forge::{ForgeClient, ForgeEndpoint, ForgeKind};
use crate::reconciliation::{
    PostgresObservationSink, RefreshError, RefreshReport, RepositoryRefreshBinding,
    refresh_repository,
};

#[derive(Debug, thiserror::Error)]
pub enum ManualRefreshError {
    #[error("database error: {0}")]
    Database(#[from] tokio_postgres::Error),
    #[error("repository binding was not found or is disabled")]
    BindingNotFound,
    #[error("provider kind {0} is not supported for refresh")]
    UnsupportedProvider(String),
    #[error("credential {0} is unavailable")]
    CredentialUnavailable(String),
    #[error("provider source identity is invalid: {0}")]
    InvalidSource(#[from] styrene_work_model::WorkError),
    #[error(transparent)]
    Refresh(#[from] RefreshError),
}

pub trait CredentialResolver: Send + Sync {
    fn resolve(&self, credential_ref: &str) -> Option<String>;
}

/// Resolves an opaque credential reference through the Styrene secret substrate.
/// The same value is accepted as an environment fallback only for standalone
/// server operation; secret contents are never persisted in PostgreSQL.
pub struct StyreneCredentialResolver;

impl CredentialResolver for StyreneCredentialResolver {
    fn resolve(&self, credential_ref: &str) -> Option<String> {
        styrene_secrets::resolve_or_env(credential_ref, credential_ref)
            .ok()
            .map(|secret| String::from_utf8_lossy(secret.expose_secret()).into_owned())
    }
}

#[derive(Clone, Debug)]
struct StoredBinding {
    installation_id: Uuid,
    provider_kind: String,
    base_url: String,
    credential_ref: String,
    owner: String,
    repository: String,
}

#[async_trait]
pub trait RepositoryRefresher: Send + Sync {
    async fn refresh(
        &self,
        workspace_id: Uuid,
        repository_binding_id: Uuid,
    ) -> Result<RefreshReport, ManualRefreshError>;
}

pub struct PostgresRepositoryRefresher {
    client: Arc<Mutex<Client>>,
    credentials: Arc<dyn CredentialResolver>,
}

impl PostgresRepositoryRefresher {
    pub async fn connect(
        database_url: &str,
        credentials: Arc<dyn CredentialResolver>,
    ) -> Result<Self, ManualRefreshError> {
        let (client, connection) = tokio_postgres::connect(database_url, NoTls).await?;
        tokio::spawn(async move {
            if let Err(error) = connection.await {
                tracing::error!(%error, "repository refresh database connection failed");
            }
        });
        Ok(Self {
            client: Arc::new(Mutex::new(client)),
            credentials,
        })
    }

    async fn binding(
        &self,
        workspace_id: Uuid,
        repository_binding_id: Uuid,
    ) -> Result<StoredBinding, ManualRefreshError> {
        let client = self.client.lock().await;
        let row = client
            .query_opt(
                "SELECT i.id, i.provider_kind, i.base_url, i.credential_ref, r.owner, r.name\n\
                 FROM repository_bindings r\n\
                 JOIN provider_installations i\n\
                   ON i.workspace_id = r.workspace_id AND i.id = r.installation_id\n\
                 WHERE r.workspace_id = $1 AND r.id = $2\n\
                   AND r.enabled = TRUE AND i.enabled = TRUE",
                &[&workspace_id, &repository_binding_id],
            )
            .await?
            .ok_or(ManualRefreshError::BindingNotFound)?;
        Ok(StoredBinding {
            installation_id: row.get(0),
            provider_kind: row.get(1),
            base_url: row.get(2),
            credential_ref: row.get(3),
            owner: row.get(4),
            repository: row.get(5),
        })
    }
}

#[async_trait]
impl RepositoryRefresher for PostgresRepositoryRefresher {
    async fn refresh(
        &self,
        workspace_id: Uuid,
        repository_binding_id: Uuid,
    ) -> Result<RefreshReport, ManualRefreshError> {
        let stored = self.binding(workspace_id, repository_binding_id).await?;
        let token = self
            .credentials
            .resolve(&stored.credential_ref)
            .ok_or_else(|| {
                ManualRefreshError::CredentialUnavailable(stored.credential_ref.clone())
            })?;
        let (kind, forge): (ForgeKind, Box<dyn ForgeClient>) = match stored.provider_kind.as_str() {
            "github" => (
                ForgeKind::GitHub,
                Box::new(GitHubForgeClient::new(
                    ForgeEndpoint {
                        id: stored.installation_id.to_string(),
                        kind: ForgeKind::GitHub,
                        base_url: stored.base_url.clone(),
                        token_secret: Some(stored.credential_ref.clone()),
                    },
                    Some(token),
                )),
            ),
            "forgejo" => (
                ForgeKind::Forgejo,
                Box::new(ForgejoForgeClient::new(
                    ForgeEndpoint {
                        id: stored.installation_id.to_string(),
                        kind: ForgeKind::Forgejo,
                        base_url: stored.base_url.clone(),
                        token_secret: Some(stored.credential_ref.clone()),
                    },
                    Some(token),
                )),
            ),
            _ => {
                return Err(ManualRefreshError::UnsupportedProvider(
                    stored.provider_kind,
                ));
            }
        };
        let provider = match kind {
            ForgeKind::GitHub => "github",
            ForgeKind::Forgejo => "forgejo",
            _ => {
                return Err(ManualRefreshError::UnsupportedProvider(
                    stored.provider_kind,
                ));
            }
        };
        let binding = RepositoryRefreshBinding {
            workspace_id,
            installation_id: stored.installation_id,
            source_id: SourceId::new(format!("{provider}-{}", stored.installation_id))?,
            repository_binding_id,
            forge_kind: provider.into(),
            owner: stored.owner,
            repository: stored.repository,
        };
        let sink = PostgresObservationSink::new(Arc::clone(&self.client));
        Ok(refresh_repository(forge.as_ref(), &sink, &binding).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MissingCredentials;
    impl CredentialResolver for MissingCredentials {
        fn resolve(&self, _: &str) -> Option<String> {
            None
        }
    }

    #[test]
    fn missing_credentials_do_not_fabricate_a_token() {
        assert!(MissingCredentials.resolve("forge.hub.token").is_none());
    }

    #[test]
    fn errors_do_not_contain_secret_values() {
        let error = ManualRefreshError::CredentialUnavailable("forge.hub.token".into());
        assert_eq!(
            error.to_string(),
            "credential forge.hub.token is unavailable"
        );
    }
}
