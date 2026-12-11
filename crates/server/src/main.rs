use apparatus_core::{Dataset, Engine};
use apparatus_server::{db::Db, router, AppState};
use std::{net::SocketAddr, path::PathBuf};
use tracing_subscriber::EnvFilter;

/// Configuration via environment:
/// * `PORT` (default 8787)
/// * `DATABASE_URL` — PostgreSQL connection string. When set, the database is the
///   source of truth: migrations run on start, an empty database is seeded, and
///   the admin API can write to it. When unset, the server runs read-only in memory.
/// * `APPARATUS_ADMIN_TOKEN` — bearer token for `/api/admin/*` (disabled when unset).
/// * `APPARATUS_DATA` — dataset JSON (same shape as `GET /api/dataset`) used instead
///   of the embedded curated set, to seed an empty database or to serve in memory.
/// * `APPARATUS_SEED=0` — do not seed an empty database.
/// * `APPARATUS_STATIC` — directory with the built web app to serve at `/`.
#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,tower_http=info".into()))
        .init();

    let state = match std::env::var("DATABASE_URL").ok().filter(|u| !u.is_empty()) {
        Some(url) => {
            let db = Db::connect(&url).await.unwrap_or_else(|e| panic!("connect to database: {e}"));
            db.migrate().await.unwrap_or_else(|e| panic!("run migrations: {e}"));
            let seed = std::env::var("APPARATUS_SEED").map(|v| v != "0").unwrap_or(true);
            if seed && db.is_empty().await.expect("query database") {
                let ds = initial_dataset();
                tracing::info!(trends = ds.trends.len(), "empty database: seeding");
                db.import(&ds, "model").await.unwrap_or_else(|e| panic!("seed database: {e}"));
            }
            let admin_token = std::env::var("APPARATUS_ADMIN_TOKEN").ok();
            if admin_token.as_deref().is_none_or(str::is_empty) {
                tracing::warn!("APPARATUS_ADMIN_TOKEN not set: admin API disabled");
            }
            let state = AppState::with_db(db, admin_token).await.unwrap_or_else(|e| panic!("load dataset: {e}"));
            tracing::info!(trends = state.engine().dataset().trends.len(), "storage: postgres");
            state
        }
        None => {
            tracing::info!("DATABASE_URL not set: serving read-only from memory");
            AppState::memory(Engine::new(initial_dataset()))
        }
    };

    let static_dir = std::env::var("APPARATUS_STATIC").ok().map(PathBuf::from);
    let app = router(state, static_dir);

    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8787);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("AppAratus API listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind");
    axum::serve(listener, app).await.expect("server");
}

fn initial_dataset() -> Dataset {
    match std::env::var("APPARATUS_DATA") {
        Ok(path) => {
            let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path}: {e}"));
            serde_json::from_str(&raw).unwrap_or_else(|e| panic!("parse {path}: {e}"))
        }
        Err(_) => apparatus_core::seed::dataset(),
    }
}
