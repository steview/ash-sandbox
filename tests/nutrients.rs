use pantry::nutrients::{self, Nutrients};
use rust_decimal::Decimal;
use sqlx::PgPool;
use sqlx::error::ErrorKind;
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

/// Inserts a row with the values in the order the columns are declared.
async fn insert_nutrients<'a>(
    pool: &PgPool,
    item_id: Uuid,
    values: [impl Into<Option<&'a str>>; 4],
) -> sqlx::Result<()> {
    let [energy, protein, fat, carbohydrate] = values.map(Into::into);
    sqlx::query(
        "INSERT INTO item_nutrients (item_id, energy_kcal, protein_g, fat_g, carbohydrate_g) \
         VALUES ($1, $2::numeric, $3::numeric, $4::numeric, $5::numeric)",
    )
    .bind(item_id)
    .bind(energy)
    .bind(protein)
    .bind(fat)
    .bind(carbohydrate)
    .execute(pool)
    .await?;
    Ok(())
}

async fn count_nutrients(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM item_nutrients")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn reads_back_an_inserted_row(pool: PgPool) {
    let id = insert_item(&pool).await;
    insert_nutrients(&pool, id, ["379", "13.15", "6.52", "99999.99"])
        .await
        .unwrap();

    let found = nutrients::find(&pool, id).await.unwrap();

    assert_eq!(
        found,
        Some(Nutrients {
            item_id: id,
            energy_kcal: Decimal::new(37900, 2),
            protein_g: Decimal::new(1315, 2),
            fat_g: Decimal::new(652, 2),
            carbohydrate_g: Decimal::new(9_999_999, 2),
        })
    );
}

#[sqlx::test]
async fn finds_nothing_for_an_item_without_nutrients(pool: PgPool) {
    let id = insert_item(&pool).await;
    let other = insert_item(&pool).await;
    insert_nutrients(&pool, other, ["1"; 4]).await.unwrap();

    assert_eq!(nutrients::find(&pool, id).await.unwrap(), None);
    let found = nutrients::find(&pool, other).await.unwrap().unwrap();
    assert_eq!(found.item_id, other);
}

#[sqlx::test]
async fn rejects_a_negative_value_in_any_column(pool: PgPool) {
    let id = insert_item(&pool).await;
    for column in 0..4 {
        let mut values = ["1"; 4];
        values[column] = "-0.01";
        let err = insert_nutrients(&pool, id, values).await.unwrap_err();
        assert!(
            err.as_database_error().unwrap().is_check_violation(),
            "column {column}: {err}"
        );
    }
}

#[sqlx::test]
async fn accepts_zero_in_every_column(pool: PgPool) {
    let id = insert_item(&pool).await;
    insert_nutrients(&pool, id, ["0"; 4]).await.unwrap();

    let found = nutrients::find(&pool, id).await.unwrap();

    assert_eq!(
        found,
        Some(Nutrients {
            item_id: id,
            energy_kcal: Decimal::ZERO,
            protein_g: Decimal::ZERO,
            fat_g: Decimal::ZERO,
            carbohydrate_g: Decimal::ZERO,
        })
    );
}

#[sqlx::test]
async fn rounds_every_column_to_two_decimal_places(pool: PgPool) {
    let id = insert_item(&pool).await;
    insert_nutrients(&pool, id, ["0.005"; 4]).await.unwrap();

    let found = nutrients::find(&pool, id).await.unwrap();

    let rounded = Decimal::new(1, 2);
    assert_eq!(
        found,
        Some(Nutrients {
            item_id: id,
            energy_kcal: rounded,
            protein_g: rounded,
            fat_g: rounded,
            carbohydrate_g: rounded,
        })
    );
}

#[sqlx::test]
async fn rejects_a_value_of_100000_in_any_column(pool: PgPool) {
    let id = insert_item(&pool).await;
    for column in 0..4 {
        let mut values = ["1"; 4];
        values[column] = "100000";
        let err = insert_nutrients(&pool, id, values).await.unwrap_err();
        // 22003 is numeric_value_out_of_range.
        assert_eq!(
            err.as_database_error().unwrap().code().as_deref(),
            Some("22003"),
            "column {column}: {err}"
        );
    }
}

#[sqlx::test]
async fn rejects_a_null_value_in_any_column(pool: PgPool) {
    let id = insert_item(&pool).await;
    for column in 0..4 {
        let mut values = [Some("1"); 4];
        values[column] = None;
        let err = insert_nutrients(&pool, id, values).await.unwrap_err();
        assert_eq!(
            err.as_database_error().unwrap().kind(),
            ErrorKind::NotNullViolation,
            "column {column}: {err}"
        );
    }
}

#[sqlx::test]
async fn rejects_a_second_row_for_an_item(pool: PgPool) {
    let id = insert_item(&pool).await;
    insert_nutrients(&pool, id, ["1"; 4]).await.unwrap();

    let err = insert_nutrients(&pool, id, ["2"; 4]).await.unwrap_err();

    assert!(
        err.as_database_error().unwrap().is_unique_violation(),
        "{err}"
    );
}

#[sqlx::test]
async fn nutrients_are_deleted_with_their_item(pool: PgPool) {
    let id = insert_item(&pool).await;
    insert_nutrients(&pool, id, ["1"; 4]).await.unwrap();

    sqlx::query("DELETE FROM items WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(count_nutrients(&pool).await, 0);
}

#[sqlx::test(migrations = false)]
async fn migrates_a_database_with_existing_items(pool: PgPool) {
    sqlx::migrate!("./migrations")
        .run_to(1, &pool)
        .await
        .unwrap();
    insert_item(&pool).await;

    pantry::migrate(&pool).await.unwrap();

    assert_eq!(count_nutrients(&pool).await, 0);
}
