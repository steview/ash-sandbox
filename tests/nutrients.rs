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

async fn insert_values(pool: &PgPool, id: Uuid, values: [&str; 4]) -> Result<(), sqlx::Error> {
    insert_optional(pool, id, values.map(Some)).await
}

async fn insert_optional(
    pool: &PgPool,
    id: Uuid,
    values: [Option<&str>; 4],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO item_nutrients (item_id, energy_kcal, protein_g, fat_g, carbohydrate_g) \
         VALUES ($1, $2::numeric, $3::numeric, $4::numeric, $5::numeric)",
    )
    .bind(id)
    .bind(values[0])
    .bind(values[1])
    .bind(values[2])
    .bind(values[3])
    .execute(pool)
    .await
    .map(|_| ())
}

async fn insert_nutrients(pool: &PgPool, id: Uuid, energy: &str) -> Result<(), sqlx::Error> {
    insert_values(pool, id, [energy, "13.5", "6.75", "60"]).await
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
async fn rejects_a_negative_value_in_each_column(pool: PgPool) {
    let id = insert_item(&pool).await;
    for column in 0..4 {
        let mut values = ["1"; 4];
        values[column] = "-1";
        let err = insert_values(&pool, id, values).await.unwrap_err();
        assert!(
            err.as_database_error()
                .is_some_and(|e| e.is_check_violation()),
            "column {column} should fail a check, got {err}"
        );
    }
    assert_eq!(nutrients::find_for_item(&pool, id).await.unwrap(), None);
}

#[sqlx::test]
async fn accepts_zero_in_every_column(pool: PgPool) {
    let id = insert_item(&pool).await;
    insert_values(&pool, id, ["0"; 4]).await.unwrap();
    let found = nutrients::find_for_item(&pool, id).await.unwrap().unwrap();
    assert_eq!(found.energy_kcal, Decimal::ZERO);
    assert_eq!(found.protein_g, Decimal::ZERO);
    assert_eq!(found.fat_g, Decimal::ZERO);
    assert_eq!(found.carbohydrate_g, Decimal::ZERO);
}

#[sqlx::test(migrations = false)]
async fn migrates_a_database_that_already_has_items(pool: PgPool) {
    let migrator = sqlx::migrate!("./migrations");
    migrator.run_to(1, &pool).await.unwrap();
    let id = insert_item(&pool).await;

    migrator.run(&pool).await.unwrap();

    let (items,): (i64,) = sqlx::query_as("SELECT count(*) FROM items")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(items, 1);
    assert_eq!(nutrients::find_for_item(&pool, id).await.unwrap(), None);
    insert_nutrients(&pool, id, "1").await.unwrap();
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

#[sqlx::test]
async fn rejects_a_second_row_for_the_same_item(pool: PgPool) {
    let id = insert_item(&pool).await;
    insert_nutrients(&pool, id, "1").await.unwrap();
    let err = insert_nutrients(&pool, id, "2").await.unwrap_err();
    assert!(
        err.as_database_error()
            .is_some_and(|e| e.is_unique_violation())
    );
}

#[sqlx::test]
async fn rejects_null_in_each_column(pool: PgPool) {
    let id = insert_item(&pool).await;
    for column in 0..4 {
        let mut values = [Some("1"); 4];
        values[column] = None;
        let err = insert_optional(&pool, id, values).await.unwrap_err();
        assert!(
            err.as_database_error()
                .is_some_and(|e| matches!(e.kind(), sqlx::error::ErrorKind::NotNullViolation)),
            "column {column} should be NOT NULL, got {err}"
        );
    }
}

#[sqlx::test]
async fn enforces_numeric_precision_and_scale(pool: PgPool) {
    let id = insert_item(&pool).await;
    let err = insert_nutrients(&pool, id, "100000").await.unwrap_err();
    assert_eq!(
        err.as_database_error().and_then(|e| e.code()).as_deref(),
        Some("22003")
    );

    insert_values(&pool, id, ["99999.99", "1.005", "1", "1"])
        .await
        .unwrap();
    let found = nutrients::find_for_item(&pool, id).await.unwrap().unwrap();
    assert_eq!(found.energy_kcal, Decimal::new(9_999_999, 2));
    assert_eq!(found.protein_g.to_string(), "1.01");
}
