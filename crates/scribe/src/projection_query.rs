//! Workspace-scoped current-projection queries.

use serde::{Deserialize, Serialize};
use styrene_work_model::WorkItem;
use tokio_postgres::{GenericClient, Row, types::ToSql};
use uuid::Uuid;

pub const DEFAULT_PAGE_SIZE: i64 = 50;
pub const MAX_PAGE_SIZE: i64 = 200;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectionFilter {
    pub repository_binding_id: Option<Uuid>,
    pub lifecycle_category: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectionCursor {
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub id: Uuid,
}

#[derive(Debug, Clone)]
pub struct ProjectionPage {
    pub items: Vec<WorkItem>,
    pub next_cursor: Option<ProjectionCursor>,
}

#[derive(Debug, thiserror::Error)]
pub enum ProjectionQueryError {
    #[error("database error: {0}")]
    Database(#[from] tokio_postgres::Error),
    #[error("invalid projection query: {0}")]
    Invalid(String),
    #[error("work item was not found in the requested workspace")]
    NotFound,
}

pub type Result<T> = std::result::Result<T, ProjectionQueryError>;

pub async fn get_work_item<C>(
    client: &C,
    workspace_id: Uuid,
    work_item_id: Uuid,
) -> Result<WorkItem>
where
    C: GenericClient + Sync,
{
    let row = client
        .query_opt(
            "SELECT projection FROM current_work_items WHERE workspace_id = $1 AND id = $2",
            &[&workspace_id, &work_item_id],
        )
        .await?
        .ok_or(ProjectionQueryError::NotFound)?;
    let item = decode_row(&row)?;
    if item.id.to_string() != work_item_id.to_string() {
        return Err(ProjectionQueryError::Invalid(
            "stored work item identifier does not match its row key".into(),
        ));
    }
    Ok(item)
}

pub async fn list_work_items<C>(
    client: &C,
    workspace_id: Uuid,
    filter: &ProjectionFilter,
    cursor: Option<&ProjectionCursor>,
    limit: i64,
) -> Result<ProjectionPage>
where
    C: GenericClient + Sync,
{
    if !(1..=MAX_PAGE_SIZE).contains(&limit) {
        return Err(ProjectionQueryError::Invalid(format!(
            "limit must be between 1 and {MAX_PAGE_SIZE}"
        )));
    }

    let mut sql = String::from(
        "SELECT id, projection, updated_at FROM current_work_items WHERE workspace_id = $1",
    );
    let mut owned: Vec<Box<dyn ToSql + Sync>> = vec![Box::new(workspace_id)];

    if let Some(repository_binding_id) = filter.repository_binding_id {
        owned.push(Box::new(repository_binding_id));
        sql.push_str(&format!(" AND repository_binding_id = ${}", owned.len()));
    }
    if let Some(category) = filter.lifecycle_category.as_deref() {
        validate_lifecycle_category(category)?;
        owned.push(Box::new(category.to_owned()));
        sql.push_str(&format!(" AND lifecycle_category = ${}", owned.len()));
    }
    if let Some(cursor) = cursor {
        owned.push(Box::new(cursor.updated_at));
        let timestamp_parameter = owned.len();
        owned.push(Box::new(cursor.id));
        let id_parameter = owned.len();
        sql.push_str(&format!(
            " AND (updated_at, id) < (${timestamp_parameter}, ${id_parameter})"
        ));
    }

    owned.push(Box::new(limit + 1));
    sql.push_str(&format!(
        " ORDER BY updated_at DESC, id DESC LIMIT ${}",
        owned.len()
    ));
    let params: Vec<&(dyn ToSql + Sync)> = owned.iter().map(Box::as_ref).collect();
    let mut rows = client.query(&sql, &params).await?;
    let has_more = rows.len() as i64 > limit;
    if has_more {
        rows.pop();
    }

    let mut items = Vec::with_capacity(rows.len());
    for row in &rows {
        let row_id: Uuid = row.get("id");
        let item = decode_row(row)?;
        if item.id.to_string() != row_id.to_string() {
            return Err(ProjectionQueryError::Invalid(
                "stored work item identifier does not match its row key".into(),
            ));
        }
        items.push(item);
    }
    let next_cursor = if has_more {
        rows.last().map(|row| ProjectionCursor {
            updated_at: row.get("updated_at"),
            id: row.get("id"),
        })
    } else {
        None
    };

    Ok(ProjectionPage { items, next_cursor })
}

fn decode_row(row: &Row) -> Result<WorkItem> {
    let projection: serde_json::Value = row.get("projection");
    serde_json::from_value(projection).map_err(|error| {
        ProjectionQueryError::Invalid(format!("invalid persisted work projection: {error}"))
    })
}

fn validate_lifecycle_category(category: &str) -> Result<()> {
    match category {
        "proposed" | "planned" | "active" | "blocked" | "completed" | "cancelled" | "unknown" => {
            Ok(())
        }
        _ => Err(ProjectionQueryError::Invalid(format!(
            "unsupported lifecycle category: {category}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle_filter_rejects_unbounded_values() {
        assert!(validate_lifecycle_category("active").is_ok());
        assert!(validate_lifecycle_category("active' OR TRUE --").is_err());
    }

    #[test]
    fn page_contract_has_bounded_defaults() {
        assert_eq!(DEFAULT_PAGE_SIZE, 50);
        assert_eq!(MAX_PAGE_SIZE, 200);
        assert!(MAX_PAGE_SIZE > DEFAULT_PAGE_SIZE);
    }

    #[test]
    fn cursor_round_trips_as_a_stable_contract() {
        let cursor = ProjectionCursor {
            updated_at: "2026-07-13T12:00:00Z".parse().unwrap(),
            id: Uuid::parse_str("0198ff38-2dc0-7e37-b7ba-5eb5c483ae4a").unwrap(),
        };
        let encoded = serde_json::to_string(&cursor).unwrap();
        assert_eq!(
            serde_json::from_str::<ProjectionCursor>(&encoded).unwrap(),
            cursor
        );
    }
}
