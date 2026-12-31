//! Nutrition facts for pantry items.

use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, PartialEq, sqlx::FromRow)]
pub struct Nutrients {
    pub item_id: Uuid,
    pub energy_kcal: Decimal,
    pub protein_g: Decimal,
    pub fat_g: Decimal,
    pub carbohydrate_g: Decimal,
}

/// Reads an item's nutrition facts, or `None` if it has none recorded.
pub async fn find(pool: &PgPool, item_id: Uuid) -> Result<Option<Nutrients>, sqlx::Error> {
    sqlx::query_as::<_, Nutrients>(
        "SELECT item_id, energy_kcal, protein_g, fat_g, carbohydrate_g \
         FROM item_nutrients WHERE item_id = $1",
    )
    .bind(item_id)
    .fetch_optional(pool)
    .await
}
