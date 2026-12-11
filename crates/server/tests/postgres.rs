//! Integration tests against a real PostgreSQL.
//!
//! Set `TEST_DATABASE_URL` to a role allowed to `CREATE DATABASE`, e.g.
//! `postgres://apparatus:apparatus@localhost/apparatus`. Each test creates and drops
//! its own throwaway database. Without the variable the tests are skipped.

use apparatus_core::{seed, Period};
use apparatus_server::{db::Db, router, AppState};
use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::{Connection, PgConnection};
use tower::ServiceExt;

const TOKEN: &str = "test-token";

struct TempDb {
    admin_url: String,
    name: String,
    url: String,
}

impl TempDb {
    async fn create() -> Option<Self> {
        let Ok(admin_url) = std::env::var("TEST_DATABASE_URL") else {
            eprintln!("TEST_DATABASE_URL not set: skipping PostgreSQL test");
            return None;
        };
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let name = format!("apparatus_test_{}_{}", std::process::id(), nanos % 1_000_000_000);
        let mut conn = PgConnection::connect(&admin_url).await.expect("connect TEST_DATABASE_URL");
        sqlx::query(&format!("CREATE DATABASE {name}")).execute(&mut conn).await.unwrap();
        let base = admin_url.rsplit_once('/').map(|(b, _)| b).unwrap();
        Some(Self { url: format!("{base}/{name}"), admin_url, name })
    }

    async fn drop(self) {
        let mut conn = PgConnection::connect(&self.admin_url).await.unwrap();
        sqlx::query(&format!("DROP DATABASE IF EXISTS {} WITH (FORCE)", self.name)).execute(&mut conn).await.unwrap();
    }
}

async fn seeded(url: &str) -> Db {
    let db = Db::connect(url).await.unwrap();
    db.migrate().await.unwrap();
    assert!(db.is_empty().await.unwrap());
    db.import(&seed::dataset(), "model").await.unwrap();
    db
}

async fn call(app: &Router, method: &str, uri: &str, token: Option<&str>, body: Option<Value>) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri).header("content-type", "application/json");
    if let Some(t) = token {
        req = req.header("authorization", format!("Bearer {t}"));
    }
    let body = body.map(|b| Body::from(b.to_string())).unwrap_or_else(Body::empty);
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn dataset_roundtrips_through_postgres() {
    let Some(tmp) = TempDb::create().await else { return };
    let db = seeded(&tmp.url).await;
    let loaded = db.load().await.unwrap();
    assert_eq!(loaded, seed::dataset(), "load(import(x)) must equal x");

    // Importing twice is idempotent.
    db.import(&seed::dataset(), "model").await.unwrap();
    assert_eq!(db.load().await.unwrap(), seed::dataset());
    tmp.drop().await;
}

#[tokio::test]
async fn admin_api_writes_to_postgres() {
    let Some(tmp) = TempDb::create().await else { return };
    let db = seeded(&tmp.url).await;
    let app = router(AppState::with_db(db.clone(), Some(TOKEN.into())).await.unwrap(), None);

    let (s, v) = call(&app, "GET", "/api/health", None, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["storage"], "postgres");
    assert_eq!(v["trends"], 34);

    // Auth.
    let (s, _) = call(&app, "POST", "/api/admin/reload", None, None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = call(&app, "POST", "/api/admin/reload", Some("wrong"), None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    // Create a new trend with three months of signal.
    let trend = json!({
        "id": "koplo-ambient", "name": "Koplo Ambient", "domain": "music",
        "genres": ["Dangdut Koplo", "Ambient"], "tagline": "Kendang at half speed, drowned in reverb.",
        "description": "Test trend.", "origin": "Surabaya", "roots": "Dangdut koplo",
        "tags": ["koplo"], "references": [], "palette": ["#112233"], "related": ["funkot"],
        "signals": [
            {"period": "2026-10", "niche": 10.0, "mainstream": 1.0},
            {"period": "2026-11", "niche": 14.0, "mainstream": 1.0},
            {"period": "2026-12", "niche": 19.0, "mainstream": 2.0}
        ]
    });
    let (s, v) = call(&app, "PUT", "/api/admin/trends/koplo-ambient?source=curator", Some(TOKEN), Some(trend.clone())).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["report"]["stage"], "seed");
    let (_, v) = call(&app, "GET", "/api/health", None, None).await;
    assert_eq!(v["trends"], 35);

    // Append a month: dataset as_of moves forward, stage is recomputed.
    let (s, v) = call(
        &app, "PUT", "/api/admin/trends/koplo-ambient/signals?source=bandcamp", Some(TOKEN),
        Some(json!([{"period": "2027-01", "niche": 31.0, "mainstream": 3.0}])),
    ).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["stage"], "emerging");
    let (_, v) = call(&app, "GET", "/api/health", None, None).await;
    assert_eq!(v["as_of"], "2027-01");
    let src: String = sqlx::query_scalar("SELECT source FROM signals WHERE trend_id = 'koplo-ambient' AND period = '2027-01'")
        .fetch_one(db.pool()).await.unwrap();
    assert_eq!(src, "bandcamp");

    // Validation comes from the database constraints.
    let (s, _) = call(
        &app, "PUT", "/api/admin/trends/koplo-ambient/signals", Some(TOKEN),
        Some(json!([{"period": "2027-02", "niche": 140.0, "mainstream": 3.0}])),
    ).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let mut bad = trend.clone();
    bad["id"] = json!("other");
    let (s, _) = call(&app, "PUT", "/api/admin/trends/koplo-ambient", Some(TOKEN), Some(bad)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // Catalog item for the new trend; unknown trend is rejected by the foreign key.
    let item = json!({"id": "ka-tape", "trend_id": "koplo-ambient", "kind": "object", "title": "Slowed koplo tape",
                      "creator": null, "year": 2026, "note": "Test.", "price": "thrift"});
    let (s, _) = call(&app, "PUT", "/api/admin/catalog/ka-tape", Some(TOKEN), Some(item.clone())).await;
    assert_eq!(s, StatusCode::OK);
    let (_, v) = call(&app, "GET", "/api/catalog?trend=koplo-ambient", None, None).await;
    assert_eq!(v[0]["item"]["title"], "Slowed koplo tape");
    let mut orphan = item.clone();
    orphan["id"] = json!("orphan");
    orphan["trend_id"] = json!("nope");
    let (s, _) = call(&app, "PUT", "/api/admin/catalog/orphan", Some(TOKEN), Some(orphan)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // Scene membership.
    let scene = json!({"id": "east-java-drift", "name": "East Java Drift", "manifesto": "Slow.",
                       "cities": ["Surabaya"], "trend_ids": ["koplo-ambient", "funkot"], "palette": []});
    let (s, v) = call(&app, "PUT", "/api/admin/scenes/east-java-drift", Some(TOKEN), Some(scene)).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["trends"].as_array().unwrap().len(), 2);

    // Deleting the trend cascades to its signals, catalog and scene membership.
    let (s, _) = call(&app, "DELETE", "/api/admin/trends/koplo-ambient", Some(TOKEN), None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (s, _) = call(&app, "GET", "/api/trends/koplo-ambient", None, None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (_, v) = call(&app, "GET", "/api/catalog?trend=koplo-ambient", None, None).await;
    assert!(v.as_array().unwrap().is_empty());
    let (_, v) = call(&app, "GET", "/api/scenes/east-java-drift", None, None).await;
    assert_eq!(v["trends"].as_array().unwrap().len(), 1);
    let (s, _) = call(&app, "DELETE", "/api/admin/trends/koplo-ambient", Some(TOKEN), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // A restarted server sees the same data (persistence, not memory).
    let fresh = Db::connect(&tmp.url).await.unwrap().load().await.unwrap();
    assert_eq!(fresh.as_of, Period::new(2026, 12));
    assert!(fresh.scenes.iter().any(|s| s.id == "east-java-drift"));

    db.pool().close().await;
    tmp.drop().await;
}
