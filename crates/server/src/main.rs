use std::{net::SocketAddr, path::PathBuf, sync::Arc};
use tracing_subscriber::EnvFilter;
use undercurrent_core::{Dataset, Engine};
use undercurrent_server::router;

/// Configuration via environment:
/// * `PORT` (default 8787)
/// * `UNDERCURRENT_DATA` — path to a dataset JSON (same shape as `GET /api/dataset`);
///   falls back to the embedded curated set.
/// * `UNDERCURRENT_STATIC` — directory with the built web app to serve at `/`.
#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,tower_http=info".into()))
        .init();

    let engine = match std::env::var("UNDERCURRENT_DATA") {
        Ok(path) => {
            let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path}: {e}"));
            let ds: Dataset = serde_json::from_str(&raw).unwrap_or_else(|e| panic!("parse {path}: {e}"));
            tracing::info!(%path, trends = ds.trends.len(), "loaded dataset");
            Engine::new(ds)
        }
        Err(_) => {
            tracing::info!("using embedded curated dataset");
            undercurrent_core::embedded()
        }
    };
    let static_dir = std::env::var("UNDERCURRENT_STATIC").ok().map(PathBuf::from);
    let app = router(Arc::new(engine), static_dir);

    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8787);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("UNDERCURRENT API listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind");
    axum::serve(listener, app).await.expect("server");
}
