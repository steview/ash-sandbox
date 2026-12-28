use pantry::nutrients::{self, Nutrients};
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

async fn insert_item(pool: &PgPool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO items (id, name) VALUES ($1, 'Oats')")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    id
}

async fn insert_nutrients(
    pool: &PgPool,
    item_id: Uuid,
    energy_kcal: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO item_nutrients (item_id, energy_kcal, protein_g, fat_g, carbohydrate_g) \
         VALUES ($1, $2::numeric, 13.5, 6.9, 60.25)",
    )
    .bind(item_id)
    .bind(energy_kcal)
    .execute(pool)
    .await
    .map(|_| ())
}

fn dec(s: &str) -> Decimal {
    s.parse().unwrap()
}

#[sqlx::test]
async fn reads_back_an_inserted_row(pool: PgPool) {
    let id = insert_item(&pool).await;
    insert_nutrients(&pool, id, "372.5").await.unwrap();

    let found = nutrients::find_for_item(&pool, id).await.unwrap();
    assert_eq!(
        found,
        Some(Nutrients {
            item_id: id,
            energy_kcal: dec("372.5"),
            protein_g: dec("13.5"),
            fat_g: dec("6.9"),
            carbohydrate_g: dec("60.25"),
        })
    );
}

#[sqlx::test]
async fn returns_none_when_item_has_no_nutrients(pool: PgPool) {
    let id = insert_item(&pool).await;
    assert_eq!(nutrients::find_for_item(&pool, id).await.unwrap(), None);
}

#[sqlx::test]
async fn rejects_a_negative_value(pool: PgPool) {
    let id = insert_item(&pool).await;
    assert!(insert_nutrients(&pool, id, "-1").await.is_err());
}

#[sqlx::test]
async fn deleting_the_item_deletes_its_nutrients(pool: PgPool) {
    let id = insert_item(&pool).await;
    insert_nutrients(&pool, id, "100").await.unwrap();
    sqlx::query("DELETE FROM items WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(nutrients::find_for_item(&pool, id).await.unwrap(), None);
}
