//! Pantry: a small food-item API used as Ash's rehearsal project.

pub mod error;
pub mod items;
pub mod servings;

use axum::{Router, routing::get};
use sqlx::PgPool;

/// Shared state handed to every handler.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
}

/// Builds the application router.
pub fn app(pool: PgPool) -> Router {
    Router::new()
        .route("/health", get(health))
        .merge(items::routes())
        .merge(servings::routes())
        .with_state(AppState { pool })
}

async fn health() -> &'static str {
    "ok"
}

/// Runs the embedded database migrations.
pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}
