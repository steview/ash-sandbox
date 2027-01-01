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

async fn insert_nutrients(pool: &PgPool, id: Uuid, energy: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO item_nutrients (item_id, energy_kcal, protein_g, fat_g, carbohydrate_g) \
         VALUES ($1, $2::numeric, 13.5, 6.75, 60)",
    )
    .bind(id)
    .bind(energy)
    .execute(pool)
    .await
    .map(|_| ())
}

#[sqlx::test]
async fn reads_back_inserted_nutrients(pool: PgPool) {
    let id = insert_item(&pool).await;
    insert_nutrients(&pool, id, "372.50").await.unwrap();

    let found = nutrients::find_for_item(&pool, id).await.unwrap();
    assert_eq!(
        found,
        Some(Nutrients {
            item_id: id,
            energy_kcal: Decimal::new(37250, 2),
            protein_g: Decimal::new(1350, 2),
            fat_g: Decimal::new(675, 2),
            carbohydrate_g: Decimal::new(6000, 2),
        })
    );
}

#[sqlx::test]
async fn returns_none_without_a_row(pool: PgPool) {
    let id = insert_item(&pool).await;
    assert_eq!(nutrients::find_for_item(&pool, id).await.unwrap(), None);
}

#[sqlx::test]
async fn rejects_negative_values(pool: PgPool) {
    let id = insert_item(&pool).await;
    assert!(insert_nutrients(&pool, id, "-0.01").await.is_err());
    assert_eq!(nutrients::find_for_item(&pool, id).await.unwrap(), None);
}

#[sqlx::test]
async fn deleting_the_item_deletes_its_nutrients(pool: PgPool) {
    let id = insert_item(&pool).await;
    insert_nutrients(&pool, id, "1").await.unwrap();
    sqlx::query("DELETE FROM items WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM item_nutrients")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}
