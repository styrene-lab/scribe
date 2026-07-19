//! PostgreSQL persistence for immutable forge observations and current projections.

use chrono::{DateTime, Utc};
use serde_json::Value;
use styrene_work_model::{WorkRevision, WorkVisibility};
use tokio_postgres::{Client, Transaction};
use uuid::Uuid;

use crate::observation::ObservedWorkItem;

#[derive(Clone, Debug)]
pub struct PersistObservation<'a> {
    pub workspace_id: Uuid,
    pub repository_binding_id: Uuid,
    pub observed: &'a ObservedWorkItem,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReconcileResult {
    pub observation_id: Uuid,
    pub inserted: bool,
    pub projection_advanced: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ObservationStoreError {
    #[error("database error: {0}")]
    Database(#[from] tokio_postgres::Error),
    #[error("invalid observation: {0}")]
    Invalid(String),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, ObservationStoreError>;

pub async fn persist_observation(
    client: &mut Client,
    input: PersistObservation<'_>,
) -> Result<ReconcileResult> {
    let transaction = client.transaction().await?;
    let result = persist_in_transaction(&transaction, input).await?;
    transaction.commit().await?;
    Ok(result)
}

async fn persist_in_transaction(
    transaction: &Transaction<'_>,
    input: PersistObservation<'_>,
) -> Result<ReconcileResult> {
    let item = &input.observed.item;
    let item_workspace = parse_uuid(item.workspace_id.as_str(), "workspace_id")?;
    if item_workspace != input.workspace_id {
        return Err(ObservationStoreError::Invalid(
            "work item workspace does not match persistence scope".into(),
        ));
    }
    let revision = provider_revision(item.provenance.revision.as_ref())?;
    let native_id = item.id.to_string();
    let native_number = provider_number(&item.facets.extensions)?;
    let payload = serde_json::to_value(item)?;
    let content_hash = canonical_content_hash(&payload);
    let tombstone_reason = tombstone_reason(&item.visibility);
    let candidate_id = deterministic_observation_id(
        input.workspace_id,
        input.repository_binding_id,
        &native_id,
        revision,
    );

    let row = transaction
        .query_one(
            "INSERT INTO forge_issue_observations (\n\
                workspace_id, id, repository_binding_id, native_issue_id, native_number,\n\
                provider_revision, observed_at, payload, content_hash, tombstone_reason\n\
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)\n\
             ON CONFLICT (workspace_id, repository_binding_id, native_issue_id, provider_revision)\n\
             DO UPDATE SET provider_revision = EXCLUDED.provider_revision\n\
             RETURNING id, (xmax = 0) AS inserted",
            &[
                &input.workspace_id,
                &candidate_id,
                &input.repository_binding_id,
                &native_id,
                &native_number,
                &revision,
                &item.provenance.observed_at,
                &payload,
                &content_hash,
                &tombstone_reason,
            ],
        )
        .await?;
    let observation_id: Uuid = row.get(0);
    let inserted: bool = row.get(1);

    let authority_kind = serde_json::to_value(item.authority.kind)?
        .as_str()
        .ok_or_else(|| ObservationStoreError::Invalid("authority kind is not a string".into()))?
        .to_owned();
    let installation_id = parse_uuid(item.authority.installation_id.as_str(), "installation_id")?;
    let work_item_id = deterministic_work_item_id(input.workspace_id, &native_id);
    let projection_version = i32::try_from(item.provenance.projection_version)
        .map_err(|_| ObservationStoreError::Invalid("projection version exceeds i32".into()))?;
    let lifecycle_category = serde_json::to_value(item.lifecycle.category)?
        .as_str()
        .ok_or_else(|| ObservationStoreError::Invalid("lifecycle category is not a string".into()))?
        .to_owned();

    let updated = transaction
        .execute(
            "INSERT INTO current_work_items (\n\
                workspace_id, id, authority_kind, installation_id, repository_binding_id,\n\
                native_id, projection_version, title, lifecycle_category, native_state,\n\
                source_observation_id, source_observed_at, projection, updated_at\n\
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, now())\n\
             ON CONFLICT (workspace_id, authority_kind, installation_id, native_id)\n\
             DO UPDATE SET\n\
                repository_binding_id = EXCLUDED.repository_binding_id,\n\
                projection_version = EXCLUDED.projection_version,\n\
                title = EXCLUDED.title,\n\
                lifecycle_category = EXCLUDED.lifecycle_category,\n\
                native_state = EXCLUDED.native_state,\n\
                source_observation_id = EXCLUDED.source_observation_id,\n\
                source_observed_at = EXCLUDED.source_observed_at,\n\
                projection = EXCLUDED.projection,\n\
                updated_at = now()\n\
             WHERE current_work_items.source_observed_at < EXCLUDED.source_observed_at\n\
                OR (current_work_items.source_observed_at = EXCLUDED.source_observed_at\n\
                    AND current_work_items.source_observation_id < EXCLUDED.source_observation_id)",
            &[
                &input.workspace_id,
                &work_item_id,
                &authority_kind,
                &installation_id,
                &input.repository_binding_id,
                &native_id,
                &projection_version,
                &item.title,
                &lifecycle_category,
                &item.lifecycle.native_state,
                &observation_id,
                &item.provenance.observed_at,
                &payload,
            ],
        )
        .await?;

    Ok(ReconcileResult {
        observation_id,
        inserted,
        projection_advanced: updated == 1,
    })
}

fn provider_revision(revision: Option<&WorkRevision>) -> Result<&str> {
    match revision {
        Some(WorkRevision::Provider { revision, .. }) if !revision.is_empty() => Ok(revision),
        _ => Err(ObservationStoreError::Invalid(
            "forge observation requires a provider revision".into(),
        )),
    }
}

fn provider_number(extensions: &std::collections::BTreeMap<String, Value>) -> Result<i64> {
    let number = extensions
        .get("provider_number")
        .and_then(Value::as_u64)
        .ok_or_else(|| ObservationStoreError::Invalid("provider_number is missing".into()))?;
    i64::try_from(number)
        .map_err(|_| ObservationStoreError::Invalid("provider_number exceeds i64".into()))
}

fn tombstone_reason(visibility: &WorkVisibility) -> Option<&'static str> {
    use styrene_work_model::TombstoneReason;
    match visibility {
        WorkVisibility::Present => None,
        WorkVisibility::Tombstone { reason, .. } => Some(match reason {
            TombstoneReason::Deleted => "deleted",
            TombstoneReason::AccessRevoked => "access_revoked",
            TombstoneReason::SourceRemoved => "source_removed",
            TombstoneReason::Unknown => "unknown",
        }),
    }
}

fn deterministic_observation_id(
    workspace_id: Uuid,
    repository_binding_id: Uuid,
    native_id: &str,
    revision: &str,
) -> Uuid {
    let name = format!("{repository_binding_id}:{native_id}:{revision}");
    Uuid::new_v5(&workspace_id, name.as_bytes())
}

fn deterministic_work_item_id(workspace_id: Uuid, native_id: &str) -> Uuid {
    Uuid::new_v5(&workspace_id, native_id.as_bytes())
}

fn parse_uuid(value: &str, field: &str) -> Result<Uuid> {
    Uuid::parse_str(value)
        .map_err(|_| ObservationStoreError::Invalid(format!("{field} must be a UUID")))
}

fn canonical_content_hash(value: &Value) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    value.to_string().hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

pub async fn latest_observation_time(
    client: &Client,
    workspace_id: Uuid,
    repository_binding_id: Uuid,
) -> Result<Option<DateTime<Utc>>> {
    let row = client
        .query_one(
            "SELECT MAX(observed_at) FROM forge_issue_observations\n\
             WHERE workspace_id = $1 AND repository_binding_id = $2",
            &[&workspace_id, &repository_binding_id],
        )
        .await?;
    Ok(row.get(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observation_identity_is_stable_and_revision_sensitive() {
        let workspace = Uuid::parse_str("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa").unwrap();
        let repository = Uuid::parse_str("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb").unwrap();
        let first = deterministic_observation_id(workspace, repository, "forgejo:repo#42", "r1");
        let repeated = deterministic_observation_id(workspace, repository, "forgejo:repo#42", "r1");
        let changed = deterministic_observation_id(workspace, repository, "forgejo:repo#42", "r2");
        assert_eq!(first, repeated);
        assert_ne!(first, changed);
    }

    #[test]
    fn content_hash_is_deterministic() {
        let value = serde_json::json!({"title": "Issue", "labels": ["one"]});
        assert_eq!(
            canonical_content_hash(&value),
            canonical_content_hash(&value)
        );
        assert_ne!(
            canonical_content_hash(&value),
            canonical_content_hash(&serde_json::json!({"title": "Changed"}))
        );
    }
}
