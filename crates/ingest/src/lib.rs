//! # apparatus-ingest
//!
//! Collect → store raw readings → normalise → write `signals` → ask the API to reload.

pub mod config;
pub mod normalize;
pub mod sources;
pub mod store;

use anyhow::{bail, Context, Result};
use apparatus_core::Period;
use config::Config;
use normalize::SeriesUpdate;
use sources::Reading;
use std::collections::BTreeSet;
use std::time::Duration;

#[cfg(test)]
mod tests {
    #[test]
    fn api_base_accepts_host_port() {
        assert_eq!(super::api_base("apparatus-api:10000"), "http://apparatus-api:10000");
        assert_eq!(super::api_base("https://x.onrender.com/"), "https://x.onrender.com");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, clap::ValueEnum)]
pub enum Source {
    Wikipedia,
    Youtube,
    Discogs,
}

/// First month of history the app tracks.
pub const HISTORY_START: Period = Period::new(2024, 1);

#[derive(Debug, Clone)]
pub struct Options {
    pub config: Config,
    /// Month currently in progress.
    pub current: Period,
    /// First month to collect; default: all history for Wikipedia, only the last
    /// complete month for YouTube (quota).
    pub from: Option<Period>,
    /// Last month to collect; default: last complete month.
    pub to: Option<Period>,
    pub sources: Vec<Source>,
    pub trends: Vec<String>,
    pub dry_run: bool,
    pub skip_collect: bool,
    pub wikimedia_token: Option<String>,
    pub youtube_key: Option<String>,
    pub youtube_max_calls: usize,
    pub discogs_token: Option<String>,
    pub discogs_spacing: Duration,
    pub wikipedia_base: String,
    pub youtube_base: String,
    pub discogs_base: String,
}

#[derive(Debug, Default)]
pub struct Report {
    pub readings: Vec<Reading>,
    pub updates: Vec<SeriesUpdate>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    pub written: u64,
    pub skipped: u64,
}

/// Month containing `now` (UTC).
pub fn current_month() -> Period {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 / 86_400;
    // Civil-from-days (H. Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    Period::new(y as i32, m as u8)
}

pub async fn run(opts: &Options, pool: Option<&sqlx::PgPool>) -> Result<Report> {
    let mut report = Report::default();
    let to = opts.to.unwrap_or(opts.current.add_months(-1));
    if to >= opts.current {
        bail!("--to must be a completed month (before {})", opts.current);
    }

    // Which trends: configured ∩ requested ∩ present in the database.
    let mut trends: Vec<(&String, &config::TrendSources)> = opts
        .config
        .trends
        .iter()
        .filter(|(id, _)| opts.trends.is_empty() || opts.trends.contains(id))
        .collect();
    if let Some(pool) = pool {
        let known: BTreeSet<String> = store::trend_ids(pool).await?.into_iter().collect();
        trends.retain(|(id, _)| {
            let ok = known.contains(*id);
            if !ok {
                report.warnings.push(format!("{id}: not in database, skipped"));
            }
            ok
        });
    }

    if !opts.skip_collect {
        let client = sources::http_client();
        let want = |s: Source| opts.sources.is_empty() || opts.sources.contains(&s);

        if want(Source::Wikipedia) {
            let from = opts.from.unwrap_or(HISTORY_START);
            for (id, src) in trends.iter().filter(|(_, s)| !s.wikipedia.is_empty()) {
                let token = opts.wikimedia_token.as_deref();
                match sources::wikipedia::collect(&client, &opts.wikipedia_base, token, id, &src.wikipedia, from, to).await {
                    Ok((readings, missing)) => {
                        for m in missing {
                            report.warnings.push(format!("{id}: Wikipedia article `{m}` not found"));
                        }
                        report.readings.extend(readings);
                    }
                    Err(e) if e.is::<sources::wikipedia::RateLimited>() => {
                        report.errors.push(format!("wikipedia: {e} — stopped at `{id}`"));
                        break;
                    }
                    Err(e) => report.errors.push(format!("{id}: wikipedia: {e:#}")),
                }
            }
        }

        if want(Source::Youtube) {
            match &opts.youtube_key {
                None => report.warnings.push("YouTube skipped: YOUTUBE_API_KEY not set".into()),
                Some(key) => {
                    let from = opts.from.unwrap_or(to);
                    let months = sources::months(from, to);
                    let mut budget = opts.youtube_max_calls;
                    for (id, src) in trends.iter().filter(|(_, s)| !s.youtube.is_empty()) {
                        let cost = months.len() * src.youtube.len();
                        if cost > budget {
                            report.warnings.push(format!("{id}: YouTube skipped, call budget used up (--youtube-max-calls)"));
                            continue;
                        }
                        budget -= cost;
                        match sources::youtube::collect(&client, &opts.youtube_base, key, id, &src.youtube, &months).await {
                            Ok(r) => report.readings.extend(r),
                            Err(e) => report.errors.push(format!("{id}: youtube: {e:#}")),
                        }
                    }
                }
            }
        }

        if want(Source::Discogs) {
            match &opts.discogs_token {
                None => report.warnings.push("Discogs skipped: DISCOGS_TOKEN not set".into()),
                Some(token) => {
                    for (id, src) in trends.iter().filter(|(_, s)| !s.discogs_styles.is_empty()) {
                        match sources::discogs::collect(
                            &client, &opts.discogs_base, token, id, &src.discogs_styles, opts.current, opts.discogs_spacing,
                        )
                        .await
                        {
                            Ok((r, empty)) => {
                                for s in empty {
                                    report.warnings.push(format!("{id}: Discogs style `{s}` has no releases this year (name?)"));
                                }
                                report.readings.extend(r);
                            }
                            Err(e) => report.errors.push(format!("{id}: discogs: {e:#}")),
                        }
                    }
                }
            }
        }
    }

    // Normalise over everything known: stored readings plus this run's.
    let ids: Vec<String> = trends.iter().map(|(id, _)| id.to_string()).collect();
    let mut all = match pool {
        Some(pool) => store::load_readings(pool, &ids).await?,
        None => vec![],
    };
    if let Some(pool) = pool.filter(|_| !opts.dry_run) {
        store::save_readings(pool, &report.readings).await.context("save readings")?;
        all = store::load_readings(pool, &ids).await?;
    } else {
        all.retain(|r| !report.readings.iter().any(|n| n.trend_id == r.trend_id && n.metric == r.metric && n.period == r.period));
        all.extend(report.readings.iter().cloned());
    }
    let from = opts.from.unwrap_or(HISTORY_START);
    report.updates = normalize::normalise(&opts.config, &all, from, opts.current);

    if let Some(pool) = pool.filter(|_| !opts.dry_run) {
        let (w, s) = store::write_signals(pool, &report.updates).await.context("write signals")?;
        report.written = w;
        report.skipped = s;
    }
    Ok(report)
}

/// `host:port` (as Render's private network exposes it) or a full URL → base URL.
pub fn api_base(api: &str) -> String {
    let api = api.trim().trim_end_matches('/');
    if api.contains("://") {
        api.to_string()
    } else {
        format!("http://{api}")
    }
}

/// Ask a running API server to rebuild its engine from the database.
pub async fn reload_api(api: &str, token: &str) -> Result<()> {
    sources::http_client()
        .post(format!("{}/api/admin/reload", api_base(api)))
        .bearer_auth(token)
        .send()
        .await?
        .error_for_status()?;
    Ok(())
}
