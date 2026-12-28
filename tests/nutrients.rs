use pantry::nutrients::{self, Nutrients};
use sqlx::PgPool;
use sqlx::types::Decimal;
use uuid::Uuid;

const COLUMNS: [&str; 4] = ["energy_kcal", "protein_g", "fat_g", "carbohydrate_g"];

async fn insert_item(pool: &PgPool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO items (id, name) VALUES ($1, 'Oats')")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    id
}

/// Inserts a row where every value is 10 except `column`, which gets `value`
/// (a SQL literal such as `-1` or `null`).
async fn insert_with(
    pool: &PgPool,
    item_id: Uuid,
    column: &str,
    value: &str,
) -> Result<(), sqlx::Error> {
    let values: Vec<String> = COLUMNS
        .iter()
        .map(|c| format!("{}::numeric", if *c == column { value } else { "10" }))
        .collect();
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO item_nutrients (item_id, {}) VALUES ($1, {})",
        COLUMNS.join(", "),
        values.join(", ")
    )))
    .bind(item_id)
    .execute(pool)
    .await
    .map(|_| ())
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
async fn rejects_a_negative_value_in_every_column(pool: PgPool) {
    let id = insert_item(&pool).await;
    for column in COLUMNS {
        let err = insert_with(&pool, id, column, "-1").await.unwrap_err();
        let db_err = err.as_database_error().unwrap();
        assert!(db_err.is_check_violation(), "{column}: {err}");
        assert_eq!(
            db_err.constraint(),
            Some(format!("item_nutrients_{column}_check").as_str())
        );
    }
}

#[sqlx::test]
async fn accepts_zero_in_every_column(pool: PgPool) {
    for column in COLUMNS {
        let id = insert_item(&pool).await;
        insert_with(&pool, id, column, "0").await.unwrap();
    }
}

#[sqlx::test]
async fn rejects_a_null_value_in_every_column(pool: PgPool) {
    let id = insert_item(&pool).await;
    for column in COLUMNS {
        let err = insert_with(&pool, id, column, "null").await.unwrap_err();
        assert!(
            err.as_database_error().unwrap().code().as_deref() == Some("23502"),
            "{column}: {err}"
        );
    }
}

#[sqlx::test]
async fn limits_values_to_five_digits_before_the_point(pool: PgPool) {
    let id = insert_item(&pool).await;
    for column in COLUMNS {
        insert_with(&pool, id, column, "99999.99").await.unwrap();
        sqlx::query("DELETE FROM item_nutrients")
            .execute(&pool)
            .await
            .unwrap();
        let err = insert_with(&pool, id, column, "100000").await.unwrap_err();
        // 22003 is numeric_value_out_of_range
        assert_eq!(
            err.as_database_error().unwrap().code().as_deref(),
            Some("22003"),
            "{column}: {err}"
        );
    }
}

#[sqlx::test]
async fn rounds_values_to_two_decimal_places(pool: PgPool) {
    for column in COLUMNS {
        let id = insert_item(&pool).await;
        insert_with(&pool, id, column, "1.236").await.unwrap();
        let stored: String = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT {column}::text FROM item_nutrients WHERE item_id = $1"
        )))
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(stored, "1.24", "{column}");
    }
}

#[sqlx::test(migrations = false)]
async fn migrates_a_database_that_already_has_items(pool: PgPool) {
    sqlx::migrate!("./migrations")
        .run_to(1, &pool)
        .await
        .unwrap();
    let id = insert_item(&pool).await;

    pantry::migrate(&pool).await.unwrap();

    assert_eq!(nutrients::find_for_item(&pool, id).await.unwrap(), None);
    insert_nutrients(&pool, id, "100").await.unwrap();
    assert!(nutrients::find_for_item(&pool, id).await.unwrap().is_some());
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
