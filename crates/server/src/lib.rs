//! HTTP layer. All logic lives in `undercurrent-core`; this crate only maps
//! query strings to engine calls and engine results to JSON.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Arc};
use tower_http::{
    compression::CompressionLayer,
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use undercurrent_core::{CatalogKind, CatalogQuery, Domain, Engine, SortKey, Stage, TrendQuery};

type AppState = Arc<Engine>;

pub fn router(engine: AppState, static_dir: Option<PathBuf>) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .route("/dataset", get(dataset))
        .route("/radar", get(radar))
        .route("/pulse", get(pulse))
        .route("/trends", get(trends))
        .route("/trends/{id}", get(trend))
        .route("/trends/{id}/next", get(next_wave))
        .route("/sold-out", get(sold_out))
        .route("/scenes", get(scenes))
        .route("/scenes/{id}", get(scene))
        .route("/catalog", get(catalog))
        .with_state(engine);

    let mut app = Router::new().nest("/api", api);
    if let Some(dir) = static_dir {
        let index = dir.join("index.html");
        app = app.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)));
    }
    app.layer(CompressionLayer::new())
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
}

#[derive(Debug)]
pub enum ApiError {
    NotFound(String),
    BadRequest(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (code, msg) = match self {
            ApiError::NotFound(m) => (StatusCode::NOT_FOUND, m),
            ApiError::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
        };
        (code, Json(serde_json::json!({ "error": msg }))).into_response()
    }
}

fn parse<T: std::str::FromStr<Err = String>>(v: Option<String>) -> Result<Option<T>, ApiError> {
    v.filter(|s| !s.is_empty()).map(|s| s.parse()).transpose().map_err(ApiError::BadRequest)
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
    as_of: String,
    trends: usize,
    catalog: usize,
    scenes: usize,
}

async fn health(State(e): State<AppState>) -> Json<Health> {
    let ds = e.dataset();
    Json(Health {
        status: "ok",
        as_of: ds.as_of.to_string(),
        trends: ds.trends.len(),
        catalog: ds.catalog.len(),
        scenes: ds.scenes.len(),
    })
}

async fn dataset(State(e): State<AppState>) -> impl IntoResponse {
    Json(e.dataset().clone())
}

#[derive(Deserialize)]
struct Limit {
    limit: Option<usize>,
}

async fn radar(State(e): State<AppState>, Query(l): Query<Limit>) -> impl IntoResponse {
    Json(e.radar(l.limit.unwrap_or(10)))
}

async fn pulse(State(e): State<AppState>) -> impl IntoResponse {
    Json(e.pulse())
}

#[derive(Deserialize)]
struct TrendParams {
    domain: Option<String>,
    stage: Option<String>,
    q: Option<String>,
    sort: Option<String>,
    limit: Option<usize>,
}

async fn trends(State(e): State<AppState>, Query(p): Query<TrendParams>) -> Result<impl IntoResponse, ApiError> {
    let query = TrendQuery {
        domain: parse::<Domain>(p.domain)?,
        stage: parse::<Stage>(p.stage)?,
        sort: parse::<SortKey>(p.sort)?.unwrap_or_default(),
        q: p.q,
        limit: p.limit,
    };
    Ok(Json(e.trends(&query)))
}

async fn trend(State(e): State<AppState>, Path(id): Path<String>) -> Result<impl IntoResponse, ApiError> {
    e.detail(&id).map(Json).ok_or_else(|| ApiError::NotFound(format!("trend `{id}`")))
}

async fn next_wave(State(e): State<AppState>, Path(id): Path<String>, Query(l): Query<Limit>) -> Result<impl IntoResponse, ApiError> {
    e.trend(&id).ok_or_else(|| ApiError::NotFound(format!("trend `{id}`")))?;
    Ok(Json(e.next_wave(&id, l.limit.unwrap_or(3))))
}

async fn sold_out(State(e): State<AppState>) -> impl IntoResponse {
    Json(e.sold_out())
}

async fn scenes(State(e): State<AppState>) -> impl IntoResponse {
    Json(e.scenes())
}

async fn scene(State(e): State<AppState>, Path(id): Path<String>) -> Result<impl IntoResponse, ApiError> {
    e.scene(&id).map(Json).ok_or_else(|| ApiError::NotFound(format!("scene `{id}`")))
}

#[derive(Deserialize)]
struct CatalogParams {
    domain: Option<String>,
    kind: Option<String>,
    trend: Option<String>,
    q: Option<String>,
}

async fn catalog(State(e): State<AppState>, Query(p): Query<CatalogParams>) -> Result<impl IntoResponse, ApiError> {
    let query = CatalogQuery {
        domain: parse::<Domain>(p.domain)?,
        kind: parse::<CatalogKind>(p.kind)?,
        trend: p.trend,
        q: p.q,
    };
    Ok(Json(e.catalog(&query)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn get_json(uri: &str) -> (StatusCode, serde_json::Value) {
        let app = router(Arc::new(undercurrent_core::embedded()), None);
        let res = app.oneshot(Request::get(uri).body(Body::empty()).unwrap()).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    #[tokio::test]
    async fn endpoints() {
        let (s, v) = get_json("/api/health").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(v["status"], "ok");

        let (s, v) = get_json("/api/trends?domain=music&sort=velocity&limit=3").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(v.as_array().unwrap().len(), 3);
        assert!(v.as_array().unwrap().iter().all(|t| t["domain"] == "music"));

        let (s, v) = get_json("/api/trends/funkot").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(v["trend"]["name"], "Funkot Mutations");

        let (s, _) = get_json("/api/trends/does-not-exist").await;
        assert_eq!(s, StatusCode::NOT_FOUND);

        let (s, _) = get_json("/api/trends?domain=pop").await;
        assert_eq!(s, StatusCode::BAD_REQUEST);

        let (s, v) = get_json("/api/catalog?kind=record&domain=music").await;
        assert_eq!(s, StatusCode::OK);
        assert!(!v.as_array().unwrap().is_empty());

        for uri in ["/api/radar", "/api/sold-out", "/api/scenes", "/api/pulse", "/api/dataset", "/api/scenes/tropical-distortion"] {
            let (s, _) = get_json(uri).await;
            assert_eq!(s, StatusCode::OK, "{uri}");
        }
    }
}
