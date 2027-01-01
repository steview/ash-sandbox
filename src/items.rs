//! Pantry items: the foods a user keeps.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{AppState, error::AppError};

const MAX_TEXT_LEN: usize = 200;

#[derive(Debug, Serialize, Deserialize, PartialEq, sqlx::FromRow)]
pub struct Item {
    pub id: Uuid,
    pub name: String,
    pub brand: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct NewItem {
    pub name: String,
    pub brand: Option<String>,
}

impl NewItem {
    /// Trims the fields and checks their lengths.
    fn validated(self) -> Result<NewItem, AppError> {
        let name = self.name.trim().to_string();
        if name.is_empty() || name.chars().count() > MAX_TEXT_LEN {
            return Err(AppError::Invalid(format!(
                "name must be 1 to {MAX_TEXT_LEN} characters"
            )));
        }
        let brand = match self.brand.map(|b| b.trim().to_string()) {
            Some(b) if b.is_empty() => None,
            Some(b) if b.chars().count() > MAX_TEXT_LEN => {
                return Err(AppError::Invalid(format!(
                    "brand must be at most {MAX_TEXT_LEN} characters"
                )));
            }
            other => other,
        };
        Ok(NewItem { name, brand })
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/items", get(list).post(create))
        .route("/items/count", get(count))
        .route("/items/{id}", get(show))
}

#[derive(Debug, Serialize)]
struct ItemCount {
    count: i64,
}

async fn count(State(state): State<AppState>) -> Result<Json<ItemCount>, AppError> {
    let count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM items")
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ItemCount { count }))
}

async fn list(State(state): State<AppState>) -> Result<Json<Vec<Item>>, AppError> {
    let items = sqlx::query_as::<_, Item>(
        "SELECT id, name, brand, created_at FROM items ORDER BY lower(name), id",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(items))
}

async fn show(State(state): State<AppState>, Path(id): Path<Uuid>) -> Result<Json<Item>, AppError> {
    sqlx::query_as::<_, Item>("SELECT id, name, brand, created_at FROM items WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .map(Json)
        .ok_or(AppError::NotFound)
}

async fn create(
    State(state): State<AppState>,
    Json(input): Json<NewItem>,
) -> Result<(StatusCode, Json<Item>), AppError> {
    let input = input.validated()?;
    let item = sqlx::query_as::<_, Item>(
        "INSERT INTO items (id, name, brand) VALUES ($1, $2, $3) \
         RETURNING id, name, brand, created_at",
    )
    .bind(Uuid::new_v4())
    .bind(&input.name)
    .bind(&input.brand)
    .fetch_one(&state.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(item)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_item(name: &str, brand: Option<&str>) -> NewItem {
        NewItem {
            name: name.to_string(),
            brand: brand.map(str::to_string),
        }
    }

    #[test]
    fn trims_name_and_brand() {
        let item = new_item("  Oats ", Some(" Acme ")).validated().unwrap();
        assert_eq!(item.name, "Oats");
        assert_eq!(item.brand.as_deref(), Some("Acme"));
    }

    #[test]
    fn blank_brand_becomes_none() {
        let item = new_item("Oats", Some("   ")).validated().unwrap();
        assert_eq!(item.brand, None);
    }

    #[test]
    fn rejects_blank_name() {
        assert!(new_item("  ", None).validated().is_err());
    }

    #[test]
    fn rejects_long_name() {
        assert!(new_item(&"a".repeat(201), None).validated().is_err());
    }

    #[test]
    fn rejects_long_brand() {
        assert!(
            new_item("Oats", Some(&"b".repeat(201)))
                .validated()
                .is_err()
        );
    }
}
