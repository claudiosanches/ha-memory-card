//! Barcodes on copies and the lookup behind a scan.

mod common;

use axum::Router;
use axum::body::Body;
use axum::extract::Query;
use axum::http::{Request, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use common::{SUPERVISOR, TestApp};
use serde_json::{Value, json};
use std::collections::HashMap;
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

/// A stand-in for UPCitemdb that knows one code, fails for another and is over
/// its limit for a third.
async fn database() -> String {
    let stub = Router::new().route(
        "/lookup",
        get(|Query(query): Query<HashMap<String, String>>| async move {
            match query.get("upc").map(String::as_str) {
                Some("4902370536485") => (
                    [("x-ratelimit-remaining", "42")],
                    axum::Json(json!({"code": "OK", "total": 1, "items": [
                        {"title": " Super Mario Odyssey - Nintendo Switch ", "brand": "Nintendo"}
                    ]})),
                )
                    .into_response(),
                Some("036000291452") => StatusCode::BAD_GATEWAY.into_response(),
                Some("96385074") => (
                    StatusCode::TOO_MANY_REQUESTS,
                    [("x-ratelimit-remaining", "0"), ("retry-after", "3600.5")],
                    axum::Json(json!({})),
                )
                    .into_response(),
                _ => (
                    StatusCode::NOT_FOUND,
                    [("x-ratelimit-remaining", "41")],
                    axum::Json(json!({"code": "NOT_FOUND"})),
                )
                    .into_response(),
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/lookup", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, stub).await.unwrap() });
    base
}

async fn look_up(app: &TestApp, code: &str) -> (StatusCode, Value) {
    app.json("GET", &format!("/api/barcodes/{code}"), None)
        .await
}

#[tokio::test]
async fn scans_find_copies_then_ask_the_database() {
    let url = database().await;
    let app = TestApp::with_env(&[("MEMORY_CARD_BARCODE_URL", &url)]).await;
    let switch = app.platform_id("switch").await;
    let (_, game) = app
        .json("POST", "/api/games", Some(json!({"title": "Hades"})))
        .await;
    let copy = json!({"platform_id": switch, "region": "eu", "format": "physical", "barcode": "0 45496 59002-4"});
    let (status, detail) = app
        .json(
            "POST",
            &format!("/api/games/{}/copies", game["id"]),
            Some(copy),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{detail}");
    assert_eq!(
        detail["releases"][0]["copies"][0]["barcode"],
        "045496590024"
    );

    let (status, owned) = look_up(&app, "045496590024").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(owned["lookup"], "in_collection");
    assert_eq!(owned["copies"][0]["title"], "Hades");
    assert_eq!(owned["copies"][0]["region"], "eu");

    let (_, found) = look_up(&app, "4902370536485").await;
    assert_eq!(found["lookup"], "found");
    assert_eq!(
        found["product"],
        json!({"title": "Super Mario Odyssey - Nintendo Switch", "brand": "Nintendo"})
    );
    assert_eq!(found["lookups_left"], 42);
    let (_, unknown) = look_up(&app, "4006381333931").await;
    assert_eq!(
        (unknown["lookup"].clone(), unknown["lookups_left"].clone()),
        (json!("not_found"), json!(41))
    );
    let (_, failed) = look_up(&app, "036000291452").await;
    assert_eq!(
        (failed["lookup"].clone(), failed["lookups_left"].clone()),
        (json!("failed"), Value::Null)
    );

    let (status, body) = look_up(&app, "4902370536484").await;
    assert_eq!(
        (status, body["code"].clone()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_barcode"))
    );
    let bad =
        json!({"platform_id": switch, "region": "eu", "format": "physical", "barcode": "12345"});
    let (status, body) = app
        .json(
            "POST",
            &format!("/api/games/{}/copies", game["id"]),
            Some(bad),
        )
        .await;
    assert_eq!(
        (status, body["field"].clone()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("barcode"))
    );
}

#[tokio::test]
async fn a_limit_pauses_lookups_until_it_resumes() {
    let url = database().await;
    let app = TestApp::with_env(&[("MEMORY_CARD_BARCODE_URL", &url)]).await;
    let before = OffsetDateTime::now_utc();
    let (_, limited) = look_up(&app, "96385074").await;
    assert_eq!(limited["lookup"], "limited");
    let resumes = OffsetDateTime::parse(limited["resumes_at"].as_str().unwrap(), &Rfc3339).unwrap();
    let wait = resumes - before;
    assert!(
        wait > Duration::minutes(59) && wait < Duration::minutes(61),
        "{wait}"
    );

    // The database knows this one, but is not asked again before then.
    let (_, paused) = look_up(&app, "4902370536485").await;
    assert_eq!(paused["lookup"], "limited");
    assert_eq!(paused["resumes_at"], limited["resumes_at"]);
    assert_eq!(paused["product"], Value::Null);
}

#[tokio::test]
async fn offline_scans_only_check_the_collection() {
    let url = database().await;
    let app = TestApp::with_env(&[
        ("MEMORY_CARD_BARCODE_URL", &url),
        ("MEMORY_CARD_EXTERNAL_SERVICES", "false"),
    ])
    .await;
    let (_, body) = look_up(&app, "4902370536485").await;
    assert_eq!(body["lookup"], "offline");
    assert_eq!(body["product"], Value::Null);
}

#[tokio::test]
async fn viewers_only_check_the_collection() {
    let url = database().await;
    let app = TestApp::with_env(&[("MEMORY_CARD_BARCODE_URL", &url)]).await;
    let request = Request::get("/api/barcodes/4902370536485")
        .header("x-remote-user-id", "viewer")
        .body(Body::empty())
        .unwrap();
    let (status, body) = app.raw(SUPERVISOR, request).await;
    assert_eq!(status, StatusCode::OK);
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["lookup"], "not_in_collection");
    assert_eq!(body["product"], Value::Null);
}

#[tokio::test]
async fn an_oversized_answer_is_refused() {
    // Streamed, so no length says how much is coming.
    let stub = Router::new().route(
        "/lookup",
        get(|| async {
            let chunks = futures_util::stream::iter(
                (0..64).map(|_| Ok::<_, std::convert::Infallible>(vec![b' '; 32 * 1024])),
            );
            Body::from_stream(chunks)
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/lookup", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, stub).await.unwrap() });

    let result = memory_card::barcodes::lookup(&memory_card::http::shared(), &url, "1").await;
    assert!(
        matches!(result, Err(memory_card::barcodes::LookupError::TooLarge)),
        "{result:?}"
    );
}

#[tokio::test]
async fn product_text_is_cut_to_what_the_api_takes() {
    let stub = Router::new().route(
        "/lookup",
        get(|| async {
            axum::Json(json!({"items": [{"title": "(".repeat(5000), "brand": "b".repeat(300)}]}))
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/lookup", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, stub).await.unwrap() });

    let product = memory_card::barcodes::lookup(&memory_card::http::shared(), &url, "1")
        .await
        .unwrap()
        .product
        .unwrap();
    assert_eq!(product.title, "(".repeat(200));
    assert_eq!(product.brand.as_deref(), Some("b".repeat(100).as_str()));
}
