//! HTTP layer. Analysis lives in `apparatus-core`, persistence in [`db`];
//! this crate maps requests to engine reads and database writes.

pub mod db;

use apparatus_core::{
    CatalogItem, CatalogKind, CatalogQuery, Dataset, Domain, Engine, Scene, SignalPoint, SortKey, Stage, Trend,
    TrendQuery,
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use db::{Db, Table};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{Arc, RwLock},
};
use tower_http::{
    compression::CompressionLayer,
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

#[derive(Clone)]
pub struct AppState {
    engine: Arc<RwLock<Arc<Engine>>>,
    db: Option<Db>,
    admin_token: Option<Arc<str>>,
}

impl AppState {
    /// Read-only state over an in-memory dataset (no database).
    pub fn memory(engine: Engine) -> Self {
        Self { engine: Arc::new(RwLock::new(Arc::new(engine))), db: None, admin_token: None }
    }

    /// Database-backed state; the engine is loaded from the database.
    pub async fn with_db(db: Db, admin_token: Option<String>) -> Result<Self, sqlx::Error> {
        let engine = Engine::new(db.load().await?);
        Ok(Self {
            engine: Arc::new(RwLock::new(Arc::new(engine))),
            db: Some(db),
            admin_token: admin_token.filter(|t| !t.is_empty()).map(Into::into),
        })
    }

    pub fn engine(&self) -> Arc<Engine> {
        self.engine.read().expect("engine lock").clone()
    }

    /// Rebuild the engine from the database.
    pub async fn reload(&self) -> Result<(), ApiError> {
        let db = self.db.as_ref().ok_or(ApiError::NoDatabase)?;
        let engine = Engine::new(db.load().await?);
        *self.engine.write().expect("engine lock") = Arc::new(engine);
        Ok(())
    }
}

pub fn router(state: AppState, static_dir: Option<PathBuf>) -> Router {
    let admin = Router::new()
        .route("/import", post(admin_import))
        .route("/reload", post(admin_reload))
        .route("/trends/{id}", put(admin_put_trend).delete(admin_delete_trend))
        .route("/trends/{id}/signals", put(admin_put_signals))
        .route("/catalog/{id}", put(admin_put_catalog).delete(admin_delete_catalog))
        .route("/scenes/{id}", put(admin_put_scene).delete(admin_delete_scene));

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
        .nest("/admin", admin)
        .with_state(state);

    let mut app = Router::new().nest("/api", api);
    if let Some(dir) = static_dir {
        let index = dir.join("index.html");
        app = app.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)));
    }
    app.layer(CompressionLayer::new())
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
}

// ───────────────────────────── errors ─────────────────────────────

#[derive(Debug)]
pub enum ApiError {
    NotFound(String),
    BadRequest(String),
    Unauthorized,
    AdminDisabled,
    NoDatabase,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        ApiError::Database(e)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (code, msg) = match self {
            ApiError::NotFound(m) => (StatusCode::NOT_FOUND, m),
            ApiError::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            ApiError::Unauthorized => (StatusCode::UNAUTHORIZED, "missing or wrong admin token".into()),
            ApiError::AdminDisabled => (StatusCode::FORBIDDEN, "admin API disabled: set APPARATUS_ADMIN_TOKEN".into()),
            ApiError::NoDatabase => (StatusCode::SERVICE_UNAVAILABLE, "no database configured: set DATABASE_URL".into()),
            ApiError::Database(e) => match e.as_database_error().and_then(|d| d.code()).as_deref() {
                // check violation, foreign-key violation, invalid text
                Some("23514") | Some("23503") | Some("22P02") => {
                    (StatusCode::BAD_REQUEST, e.as_database_error().map(|d| d.message().to_string()).unwrap_or_default())
                }
                _ => {
                    tracing::error!(error = %e, "database error");
                    (StatusCode::INTERNAL_SERVER_ERROR, "database error".into())
                }
            },
        };
        (code, Json(serde_json::json!({ "error": msg }))).into_response()
    }
}

fn parse<T: std::str::FromStr<Err = String>>(v: Option<String>) -> Result<Option<T>, ApiError> {
    v.filter(|s| !s.is_empty()).map(|s| s.parse()).transpose().map_err(ApiError::BadRequest)
}

// ───────────────────────────── public reads ─────────────────────────────

#[derive(Serialize)]
struct Health {
    status: &'static str,
    storage: &'static str,
    as_of: String,
    trends: usize,
    catalog: usize,
    scenes: usize,
}

async fn health(State(s): State<AppState>) -> Result<Json<Health>, ApiError> {
    if let Some(db) = &s.db {
        sqlx::query("SELECT 1").execute(db.pool()).await?;
    }
    let e = s.engine();
    let ds = e.dataset();
    Ok(Json(Health {
        status: "ok",
        storage: if s.db.is_some() { "postgres" } else { "memory" },
        as_of: ds.as_of.to_string(),
        trends: ds.trends.len(),
        catalog: ds.catalog.len(),
        scenes: ds.scenes.len(),
    }))
}

async fn dataset(State(s): State<AppState>) -> impl IntoResponse {
    Json(s.engine().dataset().clone())
}

#[derive(Deserialize)]
struct Limit {
    limit: Option<usize>,
}

async fn radar(State(s): State<AppState>, Query(l): Query<Limit>) -> impl IntoResponse {
    Json(s.engine().radar(l.limit.unwrap_or(10)))
}

async fn pulse(State(s): State<AppState>) -> impl IntoResponse {
    Json(s.engine().pulse())
}

#[derive(Deserialize)]
struct TrendParams {
    domain: Option<String>,
    stage: Option<String>,
    q: Option<String>,
    sort: Option<String>,
    limit: Option<usize>,
}

async fn trends(State(s): State<AppState>, Query(p): Query<TrendParams>) -> Result<impl IntoResponse, ApiError> {
    let query = TrendQuery {
        domain: parse::<Domain>(p.domain)?,
        stage: parse::<Stage>(p.stage)?,
        sort: parse::<SortKey>(p.sort)?.unwrap_or_default(),
        q: p.q,
        limit: p.limit,
    };
    Ok(Json(s.engine().trends(&query)))
}

async fn trend(State(s): State<AppState>, Path(id): Path<String>) -> Result<impl IntoResponse, ApiError> {
    s.engine().detail(&id).map(Json).ok_or_else(|| ApiError::NotFound(format!("trend `{id}`")))
}

async fn next_wave(State(s): State<AppState>, Path(id): Path<String>, Query(l): Query<Limit>) -> Result<impl IntoResponse, ApiError> {
    let e = s.engine();
    e.trend(&id).ok_or_else(|| ApiError::NotFound(format!("trend `{id}`")))?;
    Ok(Json(e.next_wave(&id, l.limit.unwrap_or(3))))
}

async fn sold_out(State(s): State<AppState>) -> impl IntoResponse {
    Json(s.engine().sold_out())
}

async fn scenes(State(s): State<AppState>) -> impl IntoResponse {
    Json(s.engine().scenes())
}

async fn scene(State(s): State<AppState>, Path(id): Path<String>) -> Result<impl IntoResponse, ApiError> {
    s.engine().scene(&id).map(Json).ok_or_else(|| ApiError::NotFound(format!("scene `{id}`")))
}

#[derive(Deserialize)]
struct CatalogParams {
    domain: Option<String>,
    kind: Option<String>,
    trend: Option<String>,
    q: Option<String>,
}

async fn catalog(State(s): State<AppState>, Query(p): Query<CatalogParams>) -> Result<impl IntoResponse, ApiError> {
    let query = CatalogQuery {
        domain: parse::<Domain>(p.domain)?,
        kind: parse::<CatalogKind>(p.kind)?,
        trend: p.trend,
        q: p.q,
    };
    Ok(Json(s.engine().catalog(&query)))
}

// ───────────────────────────── admin writes ─────────────────────────────

/// Checks `Authorization: Bearer <APPARATUS_ADMIN_TOKEN>` and returns the database.
fn authorize<'a>(s: &'a AppState, headers: &HeaderMap) -> Result<&'a Db, ApiError> {
    let expected = s.admin_token.as_deref().ok_or(ApiError::AdminDisabled)?;
    let given = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(ApiError::Unauthorized)?;
    // Constant-time comparison.
    let ok = given.len() == expected.len()
        && given.bytes().zip(expected.bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0;
    if !ok {
        return Err(ApiError::Unauthorized);
    }
    s.db.as_ref().ok_or(ApiError::NoDatabase)
}

fn check_id(path: &str, body: &str) -> Result<(), ApiError> {
    if path != body {
        return Err(ApiError::BadRequest(format!("id in path `{path}` does not match body `{body}`")));
    }
    Ok(())
}

#[derive(Deserialize)]
struct SourceParam {
    source: Option<String>,
}

fn source(p: &SourceParam) -> &str {
    p.source.as_deref().filter(|s| !s.is_empty()).unwrap_or("api")
}

#[derive(Serialize)]
struct Written {
    ok: bool,
    trends: usize,
    catalog: usize,
    scenes: usize,
    as_of: String,
}

async fn written(s: &AppState) -> Result<Json<Written>, ApiError> {
    s.reload().await?;
    let e = s.engine();
    let ds = e.dataset();
    Ok(Json(Written {
        ok: true,
        trends: ds.trends.len(),
        catalog: ds.catalog.len(),
        scenes: ds.scenes.len(),
        as_of: ds.as_of.to_string(),
    }))
}

async fn admin_import(
    State(s): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<SourceParam>,
    Json(ds): Json<Dataset>,
) -> Result<impl IntoResponse, ApiError> {
    authorize(&s, &headers)?.import(&ds, source(&q)).await?;
    written(&s).await
}

async fn admin_reload(State(s): State<AppState>, headers: HeaderMap) -> Result<impl IntoResponse, ApiError> {
    authorize(&s, &headers)?;
    written(&s).await
}

async fn admin_put_trend(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<SourceParam>,
    Json(t): Json<Trend>,
) -> Result<impl IntoResponse, ApiError> {
    let db = authorize(&s, &headers)?;
    check_id(&id, &t.id)?;
    db.put_trend(&t, source(&q)).await?;
    s.reload().await?;
    Ok(Json(s.engine().detail(&id)))
}

async fn admin_put_signals(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<SourceParam>,
    Json(points): Json<Vec<SignalPoint>>,
) -> Result<impl IntoResponse, ApiError> {
    let db = authorize(&s, &headers)?;
    if s.engine().trend(&id).is_none() {
        return Err(ApiError::NotFound(format!("trend `{id}`")));
    }
    db.put_signals(&id, &points, source(&q)).await?;
    s.reload().await?;
    Ok(Json(s.engine().report(&id).cloned()))
}

async fn admin_delete(s: &AppState, headers: &HeaderMap, table: Table, id: &str) -> Result<StatusCode, ApiError> {
    if !authorize(s, headers)?.delete(table, id).await? {
        return Err(ApiError::NotFound(format!("`{id}`")));
    }
    s.reload().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn admin_delete_trend(State(s): State<AppState>, headers: HeaderMap, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    admin_delete(&s, &headers, Table::Trends, &id).await
}

async fn admin_put_catalog(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(c): Json<CatalogItem>,
) -> Result<impl IntoResponse, ApiError> {
    let db = authorize(&s, &headers)?;
    check_id(&id, &c.id)?;
    db.put_catalog(&c).await?;
    written(&s).await
}

async fn admin_delete_catalog(State(s): State<AppState>, headers: HeaderMap, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    admin_delete(&s, &headers, Table::Catalog, &id).await
}

async fn admin_put_scene(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(sc): Json<Scene>,
) -> Result<impl IntoResponse, ApiError> {
    let db = authorize(&s, &headers)?;
    check_id(&id, &sc.id)?;
    db.put_scene(&sc).await?;
    s.reload().await?;
    Ok(Json(s.engine().scene(&id)))
}

async fn admin_delete_scene(State(s): State<AppState>, headers: HeaderMap, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    admin_delete(&s, &headers, Table::Scenes, &id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn get_json(uri: &str) -> (StatusCode, serde_json::Value) {
        let app = router(AppState::memory(apparatus_core::embedded()), None);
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
        assert_eq!(v["storage"], "memory");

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

    #[tokio::test]
    async fn admin_is_disabled_without_database() {
        let app = router(AppState::memory(apparatus_core::embedded()), None);
        let res = app
            .oneshot(Request::post("/api/admin/reload").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
    }
}
