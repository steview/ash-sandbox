use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

async fn send(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(json) => {
            req = req.header("content-type", "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or(Value::String(String::from_utf8_lossy(&bytes).into()))
    };
    (status, value)
}

#[sqlx::test]
async fn health_is_ok(pool: PgPool) {
    let app = pantry::app(pool);
    let (status, body) = send(&app, "GET", "/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, Value::String("ok".into()));
}

#[sqlx::test]
async fn creates_and_fetches_an_item(pool: PgPool) {
    let app = pantry::app(pool);
    let (status, created) = send(
        &app,
        "POST",
        "/items",
        Some(json!({ "name": " Rolled oats ", "brand": "Acme" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["name"], "Rolled oats");
    assert_eq!(created["brand"], "Acme");

    let id = created["id"].as_str().unwrap();
    let (status, fetched) = send(&app, "GET", &format!("/items/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, created);
}

#[sqlx::test]
async fn lists_items_by_name(pool: PgPool) {
    let app = pantry::app(pool);
    for name in ["pears", "Apples", "bananas"] {
        send(&app, "POST", "/items", Some(json!({ "name": name }))).await;
    }
    let (status, list) = send(&app, "GET", "/items", None).await;
    assert_eq!(status, StatusCode::OK);
    let names: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Apples", "bananas", "pears"]);
}

#[sqlx::test]
async fn rejects_an_invalid_item(pool: PgPool) {
    let app = pantry::app(pool);
    let (status, body) = send(&app, "POST", "/items", Some(json!({ "name": "   " }))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body["error"].as_str().unwrap().contains("name"));
}

#[sqlx::test]
async fn unknown_item_is_not_found(pool: PgPool) {
    let app = pantry::app(pool);
    let (status, _) = send(
        &app,
        "GET",
        "/items/00000000-0000-0000-0000-000000000000",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn counts_zero_for_an_empty_pantry(pool: PgPool) {
    let app = pantry::app(pool);
    let (status, body) = send(&app, "GET", "/items/count", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "count": 0 }));
}

#[sqlx::test]
async fn counts_the_items(pool: PgPool) {
    let app = pantry::app(pool);
    for name in ["pears", "Apples", "bananas"] {
        send(&app, "POST", "/items", Some(json!({ "name": name }))).await;
    }
    let (status, body) = send(&app, "GET", "/items/count", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "count": 3 }));
}

#[sqlx::test]
async fn count_is_not_treated_as_an_id(pool: PgPool) {
    let app = pantry::app(pool);
    let (_, created) = send(&app, "POST", "/items", Some(json!({ "name": "pears" }))).await;

    let (status, body) = send(&app, "GET", "/items/count", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "count": 1 }));

    let id = created["id"].as_str().unwrap();
    let (status, fetched) = send(&app, "GET", &format!("/items/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, created);
}
