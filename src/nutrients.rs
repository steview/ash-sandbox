//! Nutrition facts stored for each item.

use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

/// The nutrition facts for one item.
#[derive(Debug, PartialEq, sqlx::FromRow)]
pub struct Nutrients {
    pub item_id: Uuid,
    pub energy_kcal: Decimal,
    pub protein_g: Decimal,
    pub fat_g: Decimal,
    pub carbohydrate_g: Decimal,
}

/// Reads the nutrition facts for an item, or `None` if none are stored.
pub async fn find_for_item(pool: &PgPool, item_id: Uuid) -> Result<Option<Nutrients>, sqlx::Error> {
    sqlx::query_as::<_, Nutrients>(
        "SELECT item_id, energy_kcal, protein_g, fat_g, carbohydrate_g \
         FROM item_nutrients WHERE item_id = $1",
    )
    .bind(item_id)
    .fetch_optional(pool)
    .await
}
