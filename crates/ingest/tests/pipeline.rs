//! End-to-end ingest against a local mock of the Wikimedia, YouTube and Discogs APIs.
//! The mock answers in each API's documented response shape and asserts the requests.
//! The database part runs when `TEST_DATABASE_URL` is set (see server tests).

use apparatus_core::{seed, Period};
use apparatus_ingest::{config::Config, run, Options, Source};
use apparatus_server::db::Db;
use axum::{
    extract::{Path, Query},
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};
use serde_json::{json, Value};
use sqlx::{Connection, PgConnection};
use std::collections::HashMap;
use std::time::Duration;

const CFG: &str = r#"
[metrics.wikipedia_pageviews]
series = "mainstream"
floor = 100
ceiling = 100000
[metrics.youtube_videos]
series = "mainstream"
floor = 10
ceiling = 10000
[metrics.discogs_releases_ytd]
series = "niche"
kind = "ytd_snapshot"
floor = 1
ceiling = 1000

[trends.nugaze]
wikipedia = ["Shoegaze", "Does not exist"]
youtube = ["shoegaze"]
discogs_styles = ["Shoegaze"]

[trends.funkot]
wikipedia = ["Funkot"]
"#;

fn ua_ok(h: &HeaderMap) -> bool {
    h.get("user-agent").and_then(|v| v.to_str().ok()).is_some_and(|s| s.starts_with("AppAratus-ingest/"))
}

async fn wikipedia(Path(p): Path<HashMap<String, String>>, headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    assert!(ua_ok(&headers), "Wikimedia requires a descriptive User-Agent");
    let views = match p["title"].as_str() {
        "Throttled" => return Err(StatusCode::TOO_MANY_REQUESTS),
        "Shoegaze" => 10_000,
        "Funkot" => 1_000,
        _ => return Err(StatusCode::NOT_FOUND),
    };
    assert_eq!(p["start"], "2026090100");
    assert_eq!(p["end"], "2026113000");
    let items: Vec<Value> = ["2026090100", "2026100100", "2026110100"]
        .iter()
        .map(|ts| json!({"project": "en.wikipedia", "article": p["title"], "granularity": "monthly",
                         "timestamp": ts, "access": "all-access", "agent": "user", "views": views}))
        .collect();
    Ok(Json(json!({ "items": items })))
}

async fn youtube(Query(q): Query<HashMap<String, String>>, headers: HeaderMap) -> Json<Value> {
    assert_eq!(headers["x-goog-api-key"], "yt-key");
    assert!(!q.contains_key("key"), "API key must not be in the URL");
    assert_eq!(q["q"], "shoegaze");
    assert_eq!(q["type"], "video");
    assert!(q["publishedAfter"].ends_with("-01T00:00:00Z"));
    let total = if q["publishedAfter"].starts_with("2026-11") { 1000 } else { 100 };
    Json(json!({"kind": "youtube#searchListResponse", "regionCode": "US",
                "pageInfo": {"totalResults": total, "resultsPerPage": 0}, "items": []}))
}

async fn discogs(Query(q): Query<HashMap<String, String>>, headers: HeaderMap) -> Json<Value> {
    assert_eq!(headers["authorization"], "Discogs token=dc-token");
    assert!(ua_ok(&headers));
    assert_eq!(q["style"], "Shoegaze");
    assert_eq!(q["year"], "2026");
    Json(json!({"pagination": {"page": 1, "pages": 120, "per_page": 1, "items": 120, "urls": {}}, "results": []}))
}

async fn mock() -> String {
    let app = Router::new()
        .route("/wiki/metrics/pageviews/per-article/en.wikipedia/all-access/user/{title}/monthly/{start}/{end}", get(wikipedia))
        .route("/yt/search", get(youtube))
        .route("/dc/database/search", get(discogs));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

fn options(base: &str, dry_run: bool) -> Options {
    Options {
        config: Config::parse(CFG).unwrap(),
        current: Period::new(2026, 12),
        from: Some(Period::new(2026, 9)),
        to: None,
        sources: vec![Source::Wikipedia, Source::Youtube, Source::Discogs],
        trends: vec![],
        dry_run,
        skip_collect: false,
        wikimedia_token: None,
        youtube_key: Some("yt-key".into()),
        youtube_max_calls: 10,
        discogs_token: Some("dc-token".into()),
        discogs_spacing: Duration::ZERO,
        wikipedia_base: format!("{base}/wiki"),
        youtube_base: format!("{base}/yt"),
        discogs_base: format!("{base}/dc"),
    }
}

#[tokio::test]
async fn dry_run_collects_and_scores_without_database() {
    let base = mock().await;
    let report = run(&options(&base, true), None).await.unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert!(report.warnings.iter().any(|w| w.contains("`Does not exist` not found")));
    // 3 months × 2 trends of Wikipedia, 3 months of YouTube, 1 Discogs snapshot.
    assert_eq!(report.readings.len(), 6 + 3 + 1);

    let nov = report.updates.iter().find(|u| u.trend_id == "nugaze" && u.period == Period::new(2026, 11)).unwrap();
    // Wikipedia 10 000 views → 66.7; YouTube 1000 videos → 66.7.
    assert!((nov.mainstream.unwrap() - 66.67).abs() < 0.1, "{nov:?}");
    assert_eq!(nov.niche, None, "Discogs needs two snapshots before it yields a monthly value");
    assert_eq!(nov.mainstream_source, "wikipedia_pageviews+youtube_videos");
    let funkot = report.updates.iter().find(|u| u.trend_id == "funkot" && u.period == Period::new(2026, 10)).unwrap();
    assert!((funkot.mainstream.unwrap() - 33.33).abs() < 0.1);
}

#[tokio::test]
async fn wikimedia_rate_limit_stops_the_source() {
    let base = mock().await;
    let mut o = options(&base, true);
    o.sources = vec![Source::Wikipedia];
    o.config = Config::parse(&format!("{CFG}\n[trends.amapiano]\nwikipedia = [\"Throttled\"]\n")).unwrap();
    let report = run(&o, None).await.unwrap();
    // BTreeMap order: amapiano (throttled) comes first, so nothing after it is requested.
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(report.errors[0].contains("HTTP 429") && report.errors[0].contains("amapiano"));
    assert!(report.readings.is_empty());
}

#[tokio::test]
async fn youtube_budget_is_respected() {
    let base = mock().await;
    let mut o = options(&base, true);
    o.sources = vec![Source::Youtube];
    o.youtube_max_calls = 2; // nugaze needs 3 months × 1 query
    let report = run(&o, None).await.unwrap();
    assert!(report.readings.is_empty());
    assert!(report.warnings.iter().any(|w| w.contains("budget")));
}

#[tokio::test]
async fn writes_measured_signals_to_postgres() {
    let Ok(admin_url) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("TEST_DATABASE_URL not set: skipping");
        return;
    };
    let name = format!("apparatus_ingest_{}", std::process::id());
    let mut admin = PgConnection::connect(&admin_url).await.unwrap();
    sqlx::query(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)")).execute(&mut admin).await.unwrap();
    sqlx::query(&format!("CREATE DATABASE {name}")).execute(&mut admin).await.unwrap();
    let url = format!("{}/{name}", admin_url.rsplit_once('/').unwrap().0);

    let db = Db::connect(&url).await.unwrap();
    db.migrate().await.unwrap();
    db.import(&seed::dataset(), "model").await.unwrap();
    let before = db.load().await.unwrap();
    let niche_before = |ds: &apparatus_core::Dataset, p: Period| {
        ds.trends.iter().find(|t| t.id == "nugaze").unwrap().signals.iter().find(|s| s.period == p).unwrap().niche
    };

    let base = mock().await;
    let report = run(&options(&base, false), Some(db.pool())).await.unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(report.written, 6);

    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM source_readings").fetch_one(db.pool()).await.unwrap();
    assert_eq!(stored, 10);

    let after = db.load().await.unwrap();
    let nugaze = after.trends.iter().find(|t| t.id == "nugaze").unwrap();
    let nov = nugaze.signals.iter().find(|s| s.period == Period::new(2026, 11)).unwrap();
    assert!((nov.mainstream - 66.67).abs() < 0.1);
    // Niche was not measured: the modelled value stays.
    assert_eq!(nov.niche, niche_before(&before, Period::new(2026, 11)));
    let (ns, ms): (String, String) = sqlx::query_as(
        "SELECT niche_source, mainstream_source FROM signals WHERE trend_id = 'nugaze' AND period = '2026-11'",
    )
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!((ns.as_str(), ms.as_str()), ("model", "wikipedia_pageviews+youtube_videos"));
    // Untouched months keep the modelled curve.
    assert_eq!(niche_before(&after, Period::new(2025, 1)), niche_before(&before, Period::new(2025, 1)));

    // Next month's Discogs snapshot (+30 releases) produces a December niche value,
    // and the December mainstream value is carried from the stored row.
    sqlx::query("INSERT INTO source_readings (trend_id, metric, period, value) VALUES ('nugaze', 'discogs_releases_ytd', '2026-11', 90)")
        .execute(db.pool())
        .await
        .unwrap();
    let mut o = options(&base, false);
    o.skip_collect = true;
    let report = run(&o, Some(db.pool())).await.unwrap();
    let dec = report.updates.iter().find(|u| u.trend_id == "nugaze" && u.period == Period::new(2026, 12)).unwrap();
    assert_eq!(dec.niche_source, "discogs_releases_ytd");
    assert!(dec.mainstream.is_none());
    let (niche, ms_src): (f32, String) =
        sqlx::query_as("SELECT niche, mainstream_source FROM signals WHERE trend_id = 'nugaze' AND period = '2026-12'")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert!((niche - 49.2).abs() < 0.2, "log(30)/log(1000) ≈ 49.2, got {niche}");
    assert_eq!(ms_src, "model");

    db.pool().close().await;
    sqlx::query(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)")).execute(&mut admin).await.unwrap();
}
