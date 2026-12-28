use pantry::nutrients::{self, Nutrients};
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

async fn insert_item(pool: &PgPool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO items (id, name) VALUES ($1, 'Rolled oats')")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    id
}

/// Inserts a row from `[energy_kcal, protein_g, fat_g, carbohydrate_g]`.
async fn insert_nutrients(
    pool: &PgPool,
    item_id: Uuid,
    values: [&str; 4],
) -> Result<(), sqlx::Error> {
    let [energy_kcal, protein_g, fat_g, carbohydrate_g] = values;
    sqlx::query(
        "INSERT INTO item_nutrients (item_id, energy_kcal, protein_g, fat_g, carbohydrate_g) \
         VALUES ($1, $2::numeric, $3::numeric, $4::numeric, $5::numeric)",
    )
    .bind(item_id)
    .bind(energy_kcal)
    .bind(protein_g)
    .bind(fat_g)
    .bind(carbohydrate_g)
    .execute(pool)
    .await?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn migrates_a_database_with_existing_items(pool: PgPool) {
    sqlx::migrate!("./migrations")
        .run_to(1, &pool)
        .await
        .unwrap();
    let id = insert_item(&pool).await;

    pantry::migrate(&pool).await.unwrap();

    insert_nutrients(&pool, id, ["379", "13.15", "6.5", "67.7"])
        .await
        .unwrap();
}

#[sqlx::test]
async fn rejects_a_negative_value(pool: PgPool) {
    let id = insert_item(&pool).await;
    for column in 0..4 {
        let mut values = ["0"; 4];
        values[column] = "-0.01";

        let err = insert_nutrients(&pool, id, values).await.unwrap_err();

        let db_err = err.as_database_error().expect("a database error");
        assert!(db_err.is_check_violation(), "column {column}: {db_err}");
    }
}

#[sqlx::test]
async fn nutrients_are_deleted_with_their_item(pool: PgPool) {
    let id = insert_item(&pool).await;
    insert_nutrients(&pool, id, ["1", "2", "3", "4"])
        .await
        .unwrap();

    sqlx::query("DELETE FROM items WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();

    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM item_nutrients")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 0);
}

#[sqlx::test]
async fn reads_back_an_items_nutrients(pool: PgPool) {
    let item_id = insert_item(&pool).await;
    insert_nutrients(&pool, item_id, ["379", "13.15", "0", "99999.99"])
        .await
        .unwrap();

    let found = nutrients::find(&pool, item_id).await.unwrap();

    assert_eq!(
        found,
        Some(Nutrients {
            item_id,
            energy_kcal: Decimal::new(37900, 2),
            protein_g: Decimal::new(1315, 2),
            fat_g: Decimal::ZERO,
            carbohydrate_g: Decimal::new(9999999, 2),
        })
    );
}

#[sqlx::test]
async fn an_item_without_nutrients_has_none(pool: PgPool) {
    let item_id = insert_item(&pool).await;

    let found = nutrients::find(&pool, item_id).await.unwrap();

    assert_eq!(found, None);
}
