//! Monthly page views from the Wikimedia REST API (no key needed).
//! https://wikimedia.org/api/rest_v1/#/Pageviews%20data

use super::{days_in_month, Reading};
use crate::config::WIKIPEDIA;
use anyhow::{Context, Result};
use apparatus_core::Period;
use serde::Deserialize;
use std::collections::BTreeMap;

pub const DEFAULT_BASE: &str = "https://wikimedia.org/api/rest_v1";

/// Wikimedia answered 429. The run stops calling Wikimedia when this happens.
#[derive(Debug)]
pub struct RateLimited;

impl std::fmt::Display for RateLimited {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "rate limited by Wikimedia (HTTP 429). Shared cloud IPs are often throttled: run from your own \
             machine/server, or set WIKIMEDIA_TOKEN (see https://www.mediawiki.org/wiki/Wikimedia_APIs/Rate_limits)"
        )
    }
}

impl std::error::Error for RateLimited {}

#[derive(Deserialize)]
struct Response {
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    /// `YYYYMMDDHH`
    timestamp: String,
    views: u64,
}

/// Views of one article per month. `Ok(None)` when the article has no data (404).
pub async fn article_views(
    client: &reqwest::Client,
    base: &str,
    token: Option<&str>,
    title: &str,
    from: Period,
    to: Period,
) -> Result<Option<BTreeMap<Period, u64>>> {
    let start = format!("{:04}{:02}0100", from.year, from.month);
    let end = format!("{:04}{:02}{:02}00", to.year, to.month, days_in_month(to));
    let mut url = reqwest::Url::parse(base).context("wikipedia base url")?;
    url.path_segments_mut()
        .map_err(|_| anyhow::anyhow!("bad base url"))?
        .extend(["metrics", "pageviews", "per-article", "en.wikipedia", "all-access", "user"])
        .push(&title.replace(' ', "_"))
        .extend(["monthly", &start, &end]);
    let mut req = client.get(url);
    if let Some(t) = token {
        req = req.bearer_auth(t);
    }
    let res = req.send().await.with_context(|| format!("wikipedia `{title}`"))?;
    match res.status() {
        reqwest::StatusCode::NOT_FOUND => return Ok(None),
        reqwest::StatusCode::TOO_MANY_REQUESTS => return Err(RateLimited.into()),
        _ => {}
    }
    let body: Response = res.error_for_status()?.json().await.with_context(|| format!("wikipedia `{title}` body"))?;
    let mut out = BTreeMap::new();
    for it in body.items {
        let y: i32 = it.timestamp.get(0..4).and_then(|s| s.parse().ok()).context("timestamp year")?;
        let m: u8 = it.timestamp.get(4..6).and_then(|s| s.parse().ok()).context("timestamp month")?;
        out.insert(Period::new(y, m), it.views);
    }
    Ok(Some(out))
}

/// Summed monthly views over a trend's articles. Missing articles are reported in the second value.
pub async fn collect(
    client: &reqwest::Client,
    base: &str,
    token: Option<&str>,
    trend_id: &str,
    titles: &[String],
    from: Period,
    to: Period,
) -> Result<(Vec<Reading>, Vec<String>)> {
    let mut sum: BTreeMap<Period, u64> = BTreeMap::new();
    let mut missing = vec![];
    let mut found = vec![];
    for title in titles {
        match article_views(client, base, token, title, from, to).await? {
            Some(views) => {
                found.push(title.clone());
                for (p, v) in views {
                    *sum.entry(p).or_default() += v;
                }
            }
            None => missing.push(title.clone()),
        }
    }
    let query = found.join(" | ");
    let readings = sum
        .into_iter()
        .map(|(period, v)| Reading {
            trend_id: trend_id.into(),
            metric: WIKIPEDIA.into(),
            period,
            value: v as f64,
            query: query.clone(),
        })
        .collect();
    Ok((readings, missing))
}
