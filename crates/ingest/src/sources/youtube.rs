//! Videos published per month for a search query (YouTube Data API v3, `search.list`).
//! Each call costs 100 quota units. `totalResults` is YouTube's estimate.

use super::{days_in_month, Reading};
use crate::config::YOUTUBE;
use anyhow::{Context, Result};
use apparatus_core::Period;
use serde::Deserialize;

pub const DEFAULT_BASE: &str = "https://www.googleapis.com/youtube/v3";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Response {
    page_info: PageInfo,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    total_results: u64,
}

pub async fn videos_in_month(client: &reqwest::Client, base: &str, key: &str, query: &str, month: Period) -> Result<u64> {
    let after = format!("{:04}-{:02}-01T00:00:00Z", month.year, month.month);
    let before = format!("{:04}-{:02}-{:02}T23:59:59Z", month.year, month.month, days_in_month(month));
    let res: Response = client
        .get(format!("{}/search", base.trim_end_matches('/')))
        // Header rather than `key=` query parameter, so the key never appears in URLs or logs.
        .header("X-Goog-Api-Key", key)
        .query(&[
            ("part", "id"),
            ("type", "video"),
            ("maxResults", "0"),
            ("q", query),
            ("publishedAfter", &after),
            ("publishedBefore", &before),
        ])
        .send()
        .await
        .with_context(|| format!("youtube `{query}` {month}"))?
        .error_for_status()
        .with_context(|| format!("youtube `{query}` {month}"))?
        .json()
        .await?;
    Ok(res.page_info.total_results)
}

pub async fn collect(
    client: &reqwest::Client,
    base: &str,
    key: &str,
    trend_id: &str,
    queries: &[String],
    months: &[Period],
) -> Result<Vec<Reading>> {
    let mut out = vec![];
    for &period in months {
        let mut total = 0;
        for q in queries {
            total += videos_in_month(client, base, key, q, period).await?;
        }
        out.push(Reading {
            trend_id: trend_id.into(),
            metric: YOUTUBE.into(),
            period,
            value: total as f64,
            query: queries.join(" | "),
        });
    }
    Ok(out)
}
