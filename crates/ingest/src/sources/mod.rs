//! External sources. Each collector turns API responses into raw [`Reading`]s.

pub mod discogs;
pub mod wikipedia;
pub mod youtube;

use apparatus_core::Period;

/// One raw measurement of a metric for a trend in a month.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub trend_id: String,
    pub metric: String,
    pub period: Period,
    pub value: f64,
    /// What was queried (article titles, search terms, styles), joined with " | ".
    pub query: String,
}

/// Identifies the client to the APIs, as Wikimedia and Discogs require.
pub const USER_AGENT: &str = concat!(
    "AppAratus-ingest/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/syannuri/apparatus)"
);

pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .expect("http client")
}

/// Months from `from` to `to`, inclusive.
pub fn months(from: Period, to: Period) -> Vec<Period> {
    (from.index()..=to.index()).map(Period::from_index).collect()
}

/// Days in a month (for API date ranges).
pub fn days_in_month(p: Period) -> u32 {
    let leap = |y: i32| (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    match p.month {
        2 if leap(p.year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
