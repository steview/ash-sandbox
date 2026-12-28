mod common;

use axum::{Router, http::StatusCode};
use common::send;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn create_item(app: &Router, name: &str) -> String {
    let (status, item) = send(app, "POST", "/items", Some(json!({ "name": name }))).await;
    assert_eq!(status, StatusCode::CREATED);
    item["id"].as_str().unwrap().to_string()
}

async fn create_serving(app: &Router, item: &str, label: &str, grams: f64) -> (StatusCode, Value) {
    send(
        app,
        "POST",
        &format!("/items/{item}/servings"),
        Some(json!({ "label": label, "grams": grams })),
    )
    .await
}

#[sqlx::test]
async fn creates_a_serving(pool: PgPool) {
    let app = pantry::app(pool);
    let item = create_item(&app, "Bread").await;
    let (status, body) = create_serving(&app, &item, " 1 slice ", 30.0).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["label"], "1 slice");
    assert_eq!(body["grams"].as_f64(), Some(30.0));
    assert_eq!(body["item_id"], item.as_str());
    assert!(body["id"].as_str().unwrap().parse::<Uuid>().is_ok());
}

#[sqlx::test]
async fn serving_for_an_unknown_item_is_not_found(pool: PgPool) {
    let app = pantry::app(pool);
    let item = Uuid::nil().to_string();
    let (status, _) = create_serving(&app, &item, "1 slice", 30.0).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn rejects_a_weight_that_is_not_positive(pool: PgPool) {
    let app = pantry::app(pool);
    let item = create_item(&app, "Bread").await;
    for grams in [0.0, -5.0] {
        let (status, body) = create_serving(&app, &item, "1 slice", grams).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body["error"].as_str().unwrap().contains("grams"));
    }
}

#[sqlx::test]
async fn stores_grams_to_two_decimals(pool: PgPool) {
    let app = pantry::app(pool);
    let item = create_item(&app, "Bread").await;
    for (label, sent, stored) in [
        ("smallest", 0.01, 0.01),
        ("largest", 99_999.99, 99_999.99),
        ("rounded", 30.123, 30.12),
    ] {
        let (status, body) = create_serving(&app, &item, label, sent).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(body["grams"].as_f64(), Some(stored));
    }
}

#[sqlx::test]
async fn rejects_a_duplicate_label_on_the_same_item(pool: PgPool) {
    let app = pantry::app(pool);
    let item = create_item(&app, "Bread").await;
    create_serving(&app, &item, "slice", 30.0).await;
    for label in ["slice", "  slice "] {
        let (status, body) = create_serving(&app, &item, label, 40.0).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body["error"].as_str().unwrap().contains("label"));
    }
}

#[sqlx::test]
async fn labels_are_unique_per_item_and_case_sensitive(pool: PgPool) {
    let app = pantry::app(pool);
    let bread = create_item(&app, "Bread").await;
    let cake = create_item(&app, "Cake").await;
    for (item, label) in [(&bread, "slice"), (&cake, "slice"), (&bread, "Slice")] {
        let (status, _) = create_serving(&app, item, label, 30.0).await;
        assert_eq!(status, StatusCode::CREATED);
    }
}

async fn list_servings(app: &Router, item: &str) -> (StatusCode, Value) {
    send(app, "GET", &format!("/items/{item}/servings"), None).await
}

#[sqlx::test]
async fn lists_an_items_servings_by_weight_then_label(pool: PgPool) {
    let app = pantry::app(pool);
    let item = create_item(&app, "Bread").await;
    let other = create_item(&app, "Cake").await;
    for (label, grams) in [("b", 50.0), ("c", 10.0), ("a", 50.0)] {
        create_serving(&app, &item, label, grams).await;
    }
    create_serving(&app, &other, "d", 20.0).await;

    let (status, list) = list_servings(&app, &item).await;
    assert_eq!(status, StatusCode::OK);
    let servings: Vec<(&str, f64)> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["label"].as_str().unwrap(), s["grams"].as_f64().unwrap()))
        .collect();
    assert_eq!(servings, [("c", 10.0), ("a", 50.0), ("b", 50.0)]);
}

#[sqlx::test]
async fn an_item_without_servings_lists_nothing(pool: PgPool) {
    let app = pantry::app(pool);
    let item = create_item(&app, "Bread").await;
    let (status, list) = list_servings(&app, &item).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list, json!([]));
}

#[sqlx::test]
async fn listing_an_unknown_item_is_not_found(pool: PgPool) {
    let app = pantry::app(pool);
    let (status, body) = list_servings(&app, &Uuid::nil().to_string()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "not found");
}

#[sqlx::test]
async fn deleting_an_item_deletes_its_servings(pool: PgPool) {
    let app = pantry::app(pool.clone());
    let item = create_item(&app, "Bread").await;
    let (status, _) = create_serving(&app, &item, "slice", 30.0).await;
    assert_eq!(status, StatusCode::CREATED);

    sqlx::query("DELETE FROM items WHERE id = $1")
        .bind(item.parse::<Uuid>().unwrap())
        .execute(&pool)
        .await
        .unwrap();

    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM item_servings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test]
async fn an_unexpected_database_error_is_not_reported_as_a_duplicate(pool: PgPool) {
    let app = pantry::app(pool.clone());
    let item = create_item(&app, "Bread").await;
    sqlx::query("ALTER TABLE item_servings RENAME COLUMN label TO name")
        .execute(&pool)
        .await
        .unwrap();

    let (status, _) = create_serving(&app, &item, "slice", 30.0).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
}
