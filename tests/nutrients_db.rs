use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

const COLUMNS: [&str; 4] = ["energy_kcal", "protein_g", "fat_g", "carbohydrate_g"];

async fn insert_item(pool: &PgPool, name: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO items (id, name) VALUES ($1, $2)")
        .bind(id)
        .bind(name)
        .execute(pool)
        .await
        .unwrap();
    id
}

/// Inserts a nutrients row with the given text values, in column order.
async fn insert_nutrients(
    pool: &PgPool,
    item_id: Uuid,
    values: [&str; 4],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO item_nutrients (item_id, energy_kcal, protein_g, fat_g, carbohydrate_g) \
         VALUES ($1, $2::numeric, $3::numeric, $4::numeric, $5::numeric)",
    )
    .bind(item_id)
    .bind(values[0])
    .bind(values[1])
    .bind(values[2])
    .bind(values[3])
    .execute(pool)
    .await
    .map(|_| ())
}

fn code(err: &sqlx::Error) -> String {
    err.as_database_error()
        .expect("database error")
        .code()
        .expect("error code")
        .to_string()
}

fn dec(s: &str) -> Decimal {
    s.parse().unwrap()
}

#[sqlx::test]
async fn inserted_row_reads_back(pool: PgPool) {
    let id = insert_item(&pool, "Oats").await;
    insert_nutrients(&pool, id, ["389", "16.9", "6.9", "66.27"])
        .await
        .unwrap();

    let row: (Decimal, Decimal, Decimal, Decimal) = sqlx::query_as(
        "SELECT energy_kcal, protein_g, fat_g, carbohydrate_g FROM item_nutrients \
         WHERE item_id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        row,
        (dec("389.00"), dec("16.90"), dec("6.90"), dec("66.27"))
    );
}

#[sqlx::test]
async fn negative_value_is_rejected(pool: PgPool) {
    for (i, column) in COLUMNS.iter().enumerate() {
        let id = insert_item(&pool, "Oats").await;
        let mut values = ["1"; 4];
        values[i] = "-0.01";
        let err = insert_nutrients(&pool, id, values).await.unwrap_err();
        assert_eq!(code(&err), "23514", "column {column}");
        let message = err.as_database_error().unwrap().message().to_string();
        assert!(message.contains(column), "{message} should name {column}");
    }
}

#[sqlx::test]
async fn boundaries(pool: PgPool) {
    let id = insert_item(&pool, "Oats").await;
    insert_nutrients(&pool, id, ["0", "0", "0", "0"])
        .await
        .unwrap();
    let id = insert_item(&pool, "Lard").await;
    insert_nutrients(&pool, id, ["99999.99"; 4]).await.unwrap();

    for column_index in 0..4 {
        let id = insert_item(&pool, "Too much").await;
        let mut values = ["1"; 4];
        values[column_index] = "100000";
        let err = insert_nutrients(&pool, id, values).await.unwrap_err();
        assert_eq!(code(&err), "22003");
    }
}

#[sqlx::test]
async fn null_is_rejected(pool: PgPool) {
    for column in COLUMNS {
        let id = insert_item(&pool, "Oats").await;
        let values: Vec<&str> = COLUMNS
            .iter()
            .map(|c| if *c == column { "NULL" } else { "1" })
            .collect();
        let sql = format!(
            "INSERT INTO item_nutrients (item_id, energy_kcal, protein_g, fat_g, carbohydrate_g) \
             VALUES ($1, {})",
            values.join(", ")
        );
        let err = sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(id)
            .execute(&pool)
            .await
            .unwrap_err();
        assert_eq!(code(&err), "23502", "column {column}");
    }
}

#[sqlx::test]
async fn second_row_for_an_item_is_rejected(pool: PgPool) {
    let id = insert_item(&pool, "Oats").await;
    insert_nutrients(&pool, id, ["1"; 4]).await.unwrap();
    let err = insert_nutrients(&pool, id, ["2"; 4]).await.unwrap_err();
    assert_eq!(code(&err), "23505");
}

#[sqlx::test]
async fn unknown_item_is_rejected(pool: PgPool) {
    let err = insert_nutrients(&pool, Uuid::new_v4(), ["1"; 4])
        .await
        .unwrap_err();
    assert_eq!(code(&err), "23503");
}

#[sqlx::test]
async fn row_is_deleted_with_its_item(pool: PgPool) {
    let id = insert_item(&pool, "Oats").await;
    insert_nutrients(&pool, id, ["1"; 4]).await.unwrap();
    sqlx::query("DELETE FROM items WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM item_nutrients")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

fn expected(item_id: Uuid, values: [&str; 4]) -> pantry::nutrients::Nutrients {
    pantry::nutrients::Nutrients {
        item_id,
        energy_kcal: dec(values[0]),
        protein_g: dec(values[1]),
        fat_g: dec(values[2]),
        carbohydrate_g: dec(values[3]),
    }
}

#[sqlx::test]
async fn find_returns_the_stored_row(pool: PgPool) {
    let id = insert_item(&pool, "Oats").await;
    insert_nutrients(&pool, id, ["389", "16.9", "6.9", "66.27"])
        .await
        .unwrap();
    let found = pantry::nutrients::find(&pool, id).await.unwrap();
    assert_eq!(found, Some(expected(id, ["389", "16.9", "6.9", "66.27"])));
}

#[sqlx::test]
async fn find_returns_the_row_of_the_requested_item(pool: PgPool) {
    let oats = insert_item(&pool, "Oats").await;
    let rice = insert_item(&pool, "Rice").await;
    insert_nutrients(&pool, oats, ["389", "16.9", "6.9", "66.27"])
        .await
        .unwrap();
    insert_nutrients(&pool, rice, ["130", "2.7", "0.3", "28"])
        .await
        .unwrap();
    assert_eq!(
        pantry::nutrients::find(&pool, rice).await.unwrap(),
        Some(expected(rice, ["130", "2.7", "0.3", "28"]))
    );
    assert_eq!(
        pantry::nutrients::find(&pool, oats).await.unwrap(),
        Some(expected(oats, ["389", "16.9", "6.9", "66.27"]))
    );
}

#[sqlx::test]
async fn find_is_none_for_an_item_without_a_row(pool: PgPool) {
    let id = insert_item(&pool, "Oats").await;
    assert_eq!(pantry::nutrients::find(&pool, id).await.unwrap(), None);
}

#[sqlx::test]
async fn find_is_none_for_an_unknown_id(pool: PgPool) {
    assert_eq!(
        pantry::nutrients::find(&pool, Uuid::new_v4())
            .await
            .unwrap(),
        None
    );
}

#[sqlx::test]
async fn scale_is_preserved_and_extra_digits_are_rounded(pool: PgPool) {
    let id = insert_item(&pool, "Oats").await;
    insert_nutrients(&pool, id, ["1.5", "1.005", "0", "2"])
        .await
        .unwrap();
    let found = pantry::nutrients::find(&pool, id).await.unwrap().unwrap();
    assert_eq!(found.energy_kcal.to_string(), "1.50");
    assert_eq!(found.protein_g.to_string(), "1.01");
}

#[sqlx::test(migrations = false)]
async fn migrate_succeeds_on_an_empty_database(pool: PgPool) {
    pantry::migrate(&pool).await.unwrap();
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM item_nutrients")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[sqlx::test(migrations = false)]
async fn existing_items_survive_the_migration(pool: PgPool) {
    sqlx::raw_sql(include_str!("../migrations/0001_create_items.sql"))
        .execute(&pool)
        .await
        .unwrap();
    insert_item(&pool, "Oats").await;
    insert_item(&pool, "Rice").await;

    sqlx::raw_sql(include_str!("../migrations/0002_create_item_nutrients.sql"))
        .execute(&pool)
        .await
        .unwrap();

    let items: i64 = sqlx::query_scalar("SELECT count(*) FROM items")
        .fetch_one(&pool)
        .await
        .unwrap();
    let nutrients: i64 = sqlx::query_scalar("SELECT count(*) FROM item_nutrients")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!((items, nutrients), (2, 0));
}
