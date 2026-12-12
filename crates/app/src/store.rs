//! App state: an analysed dataset, embedded by default (offline-first) and
//! optionally replaced by a fresher one from the AppAratus API.

use dioxus::prelude::*;
use std::rc::Rc;
use apparatus_core::{Dataset, Engine};

/// Set at build time to sync with a server, e.g.
/// `APPARATUS_API=https://api.example.com dx build`.
/// An empty value (e.g. an unset CI variable) means no sync.
pub const API_BASE: Option<&str> = match option_env!("APPARATUS_API") {
    Some(s) if !s.is_empty() => Some(s),
    _ => None,
};

#[derive(Clone, PartialEq)]
pub enum Source {
    Embedded,
    Remote(String),
    /// Tried to sync and failed; still running on the embedded set.
    Offline(String),
}

#[derive(Clone)]
pub struct Store {
    pub engine: Rc<Engine>,
    pub source: Source,
}

impl Store {
    pub fn embedded() -> Self {
        Self { engine: Rc::new(apparatus_core::embedded()), source: Source::Embedded }
    }

    pub fn source_label(&self) -> String {
        match &self.source {
            Source::Embedded => "OFFLINE SET".into(),
            Source::Remote(_) => "LIVE SYNC".into(),
            Source::Offline(_) => "SYNC FAILED · OFFLINE SET".into(),
        }
    }
}

pub async fn fetch_remote(base: &str) -> Result<Dataset, String> {
    let url = format!("{}/api/dataset", base.trim_end_matches('/'));
    reqwest::get(&url)
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json::<Dataset>()
        .await
        .map_err(|e| e.to_string())
}

/// Install the store in context and kick off a background sync.
pub fn provide_store() {
    let mut store = use_context_provider(|| Signal::new(Store::embedded()));
    use_future(move || async move {
        let Some(base) = API_BASE else { return };
        match fetch_remote(base).await {
            Ok(ds) => store.set(Store { engine: Rc::new(Engine::new(ds)), source: Source::Remote(base.into()) }),
            Err(e) => store.write().source = Source::Offline(e),
        }
    });
}

pub fn use_store() -> Signal<Store> {
    use_context::<Signal<Store>>()
}

/// Current engine; re-renders the caller when a sync lands.
pub fn use_engine() -> Rc<Engine> {
    use_store().read().engine.clone()
}
