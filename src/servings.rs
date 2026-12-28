//! Serving sizes: named weights of an item, such as "1 slice".

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{AppState, error::AppError};

const MAX_LABEL_LEN: usize = 50;
const MIN_GRAMS: f64 = 0.01;
const MAX_GRAMS: f64 = 99_999.99;

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Serving {
    pub id: Uuid,
    pub item_id: Uuid,
    pub label: String,
    pub grams: f64,
}

#[derive(Debug, Deserialize)]
pub struct NewServing {
    pub label: String,
    pub grams: f64,
}

impl NewServing {
    /// Trims the label and checks it and the weight.
    fn validated(self) -> Result<NewServing, AppError> {
        let label = self.label.trim().to_string();
        if label.is_empty() || label.chars().count() > MAX_LABEL_LEN {
            return Err(AppError::Invalid(format!(
                "label must be 1 to {MAX_LABEL_LEN} characters"
            )));
        }
        // The column would round or overflow outside this range.
        if !(MIN_GRAMS..=MAX_GRAMS).contains(&self.grams) {
            return Err(AppError::Invalid(format!(
                "grams must be {MIN_GRAMS} to {MAX_GRAMS}"
            )));
        }
        Ok(NewServing {
            label,
            grams: self.grams,
        })
    }
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/items/{id}/servings", get(list).post(create))
}

async fn list(
    State(state): State<AppState>,
    Path(item_id): Path<Uuid>,
) -> Result<Json<Vec<Serving>>, AppError> {
    let exists = sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM items WHERE id = $1)")
        .bind(item_id)
        .fetch_one(&state.pool)
        .await?;
    if !exists {
        return Err(AppError::NotFound);
    }
    let servings = sqlx::query_as::<_, Serving>(
        "SELECT id, item_id, label, grams::float8 AS grams FROM item_servings \
         WHERE item_id = $1 ORDER BY item_servings.grams, label",
    )
    .bind(item_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(servings))
}

async fn create(
    State(state): State<AppState>,
    Path(item_id): Path<Uuid>,
    Json(input): Json<NewServing>,
) -> Result<(StatusCode, Json<Serving>), AppError> {
    let input = input.validated()?;
    let serving = sqlx::query_as::<_, Serving>(
        "INSERT INTO item_servings (id, item_id, label, grams) VALUES ($1, $2, $3, $4::numeric) \
         RETURNING id, item_id, label, grams::float8 AS grams",
    )
    .bind(Uuid::new_v4())
    .bind(item_id)
    .bind(&input.label)
    .bind(input.grams)
    .fetch_one(&state.pool)
    .await
    .map_err(|err| match err {
        sqlx::Error::Database(e) if e.is_foreign_key_violation() => AppError::NotFound,
        sqlx::Error::Database(e) if e.is_unique_violation() => {
            AppError::Invalid("this item already has a serving with that label".to_string())
        }
        other => other.into(),
    })?;
    Ok((StatusCode::CREATED, Json(serving)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn validated(label: &str, grams: f64) -> Result<NewServing, AppError> {
        NewServing {
            label: label.to_string(),
            grams,
        }
        .validated()
    }

    #[test]
    fn rejects_a_blank_label() {
        assert!(validated("", 1.0).is_err());
        assert!(validated("   ", 1.0).is_err());
    }

    #[test]
    fn limits_the_label_to_50_characters() {
        assert!(validated("a", 1.0).is_ok());
        assert!(validated(&"é".repeat(50), 1.0).is_ok());
        assert!(validated(&format!("  {}  ", "a".repeat(50)), 1.0).is_ok());
        assert!(validated(&"a".repeat(51), 1.0).is_err());
    }

    #[test]
    fn limits_grams_to_what_the_column_holds() {
        assert!(validated("cup", 0.01).is_ok());
        assert!(validated("cup", 99_999.99).is_ok());
        for grams in [0.0, -1.0, 0.001, 100_000.0] {
            assert!(validated("cup", grams).is_err(), "{grams}");
        }
    }
}
