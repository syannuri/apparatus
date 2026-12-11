//! Year-to-date release count per style (Discogs `database/search`, token required).
//! Discogs allows 60 authenticated requests per minute; calls are spaced accordingly.

use super::Reading;
use crate::config::DISCOGS;
use anyhow::{Context, Result};
use apparatus_core::Period;
use serde::Deserialize;
use std::time::Duration;

pub const DEFAULT_BASE: &str = "https://api.discogs.com";

#[derive(Deserialize)]
struct Response {
    pagination: Pagination,
}

#[derive(Deserialize)]
struct Pagination {
    items: u64,
}

pub async fn releases(client: &reqwest::Client, base: &str, token: &str, style: &str, year: i32) -> Result<u64> {
    let res: Response = client
        .get(format!("{}/database/search", base.trim_end_matches('/')))
        .header("Authorization", format!("Discogs token={token}"))
        .query(&[("type", "release"), ("style", style), ("year", &year.to_string()), ("per_page", "1")])
        .send()
        .await
        .with_context(|| format!("discogs `{style}`"))?
        .error_for_status()
        .with_context(|| format!("discogs `{style}`"))?
        .json()
        .await?;
    Ok(res.pagination.items)
}

/// Snapshot for the month in progress. Styles with zero releases are reported in the second value
/// (often a misspelled or non-existent style name).
pub async fn collect(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    trend_id: &str,
    styles: &[String],
    month: Period,
    spacing: Duration,
) -> Result<(Vec<Reading>, Vec<String>)> {
    let mut total = 0;
    let mut empty = vec![];
    for style in styles {
        let n = releases(client, base, token, style, month.year).await?;
        if n == 0 {
            empty.push(style.clone());
        }
        total += n;
        tokio::time::sleep(spacing).await;
    }
    let reading = Reading {
        trend_id: trend_id.into(),
        metric: DISCOGS.into(),
        period: month,
        value: total as f64,
        query: styles.join(" | "),
    };
    Ok((vec![reading], empty))
}
