//! `sources.toml`: how each metric is scaled and which queries map to which trend.

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Series {
    Niche,
    Mainstream,
}

/// How raw readings become a monthly value before scaling.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The reading already is a monthly amount (views in the month, videos published in the month).
    #[default]
    Flow,
    /// The reading is a running year-to-date total taken once a month; the monthly
    /// value is the difference to the previous month's snapshot.
    YtdSnapshot,
}

#[derive(Debug, Deserialize, Clone)]
pub struct MetricConfig {
    pub series: Series,
    #[serde(default)]
    pub kind: Kind,
    #[serde(default = "one")]
    pub weight: f64,
    /// Monthly value that scores 0.
    pub floor: f64,
    /// Monthly value that scores 100 (log scale in between).
    pub ceiling: f64,
}

fn one() -> f64 {
    1.0
}

#[derive(Debug, Deserialize, Clone, Default)]
pub struct TrendSources {
    /// English Wikipedia article titles; monthly views are summed.
    #[serde(default)]
    pub wikipedia: Vec<String>,
    /// YouTube search queries; monthly video counts are summed.
    #[serde(default)]
    pub youtube: Vec<String>,
    /// Discogs style names; year-to-date release counts are summed.
    #[serde(default)]
    pub discogs_styles: Vec<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Config {
    pub metrics: BTreeMap<String, MetricConfig>,
    #[serde(default)]
    pub trends: BTreeMap<String, TrendSources>,
}

pub const WIKIPEDIA: &str = "wikipedia_pageviews";
pub const YOUTUBE: &str = "youtube_videos";
pub const DISCOGS: &str = "discogs_releases_ytd";

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        Self::parse(&raw)
    }

    pub fn parse(raw: &str) -> Result<Self> {
        let cfg: Config = toml::from_str(raw).context("parse sources config")?;
        for (name, m) in &cfg.metrics {
            if !(m.floor > 0.0 && m.ceiling > m.floor) {
                bail!("metric `{name}`: need 0 < floor < ceiling");
            }
            if m.weight <= 0.0 {
                bail!("metric `{name}`: weight must be > 0");
            }
        }
        Ok(cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_config_parses() {
        let cfg = Config::parse(include_str!("../sources.toml")).unwrap();
        for m in [WIKIPEDIA, YOUTUBE, DISCOGS] {
            assert!(cfg.metrics.contains_key(m), "missing metric {m}");
        }
        assert!(cfg.trends.len() > 20);
        let known: std::collections::HashSet<String> =
            apparatus_core::seed::dataset().trends.into_iter().map(|t| t.id).collect();
        for id in cfg.trends.keys() {
            assert!(known.contains(id), "sources.toml maps unknown trend `{id}`");
        }
    }

    #[test]
    fn rejects_bad_scale() {
        let bad = "[metrics.x]\nseries = \"niche\"\nfloor = 10\nceiling = 5\n";
        assert!(Config::parse(bad).is_err());
    }
}
