use anyhow::{Context, Result};
use apparatus_core::Period;
use apparatus_ingest::{config::Config, current_month, reload_api, run, sources, Options, Source};
use clap::Parser;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;
use tracing_subscriber::EnvFilter;

/// Collect real trend signals and write them to the AppAratus database.
///
/// Examples:
///   apparatus-ingest --dry-run                          # collect + show scores, write nothing
///   apparatus-ingest                                    # monthly run: last complete month
///   apparatus-ingest --source wikipedia --from 2024-01  # backfill Wikipedia history
///   apparatus-ingest --skip-collect                     # re-normalise stored readings (after recalibrating)
#[derive(Parser, Debug)]
#[command(version)]
struct Args {
    /// Sources config (scales and trend → query mapping).
    #[arg(long, default_value = "crates/ingest/sources.toml")]
    config: PathBuf,
    /// First month to collect/normalise (YYYY-MM).
    #[arg(long, value_parser = parse_period)]
    from: Option<Period>,
    /// Last complete month to collect (YYYY-MM). Default: last month.
    #[arg(long, value_parser = parse_period)]
    to: Option<Period>,
    /// Only these sources (repeatable). Default: all.
    #[arg(long = "source", value_enum)]
    sources: Vec<Source>,
    /// Only these trend ids (repeatable). Default: all configured.
    #[arg(long = "trend")]
    trends: Vec<String>,
    /// Collect and print, but write nothing. Env: APPARATUS_INGEST_DRY_RUN=true|false.
    #[arg(long, env = "APPARATUS_INGEST_DRY_RUN")]
    dry_run: bool,
    /// Do not call external APIs; re-normalise readings already stored.
    #[arg(long)]
    skip_collect: bool,
    #[arg(long, env = "DATABASE_URL", hide_env_values = true)]
    database_url: Option<String>,
    /// Optional Wikimedia API token for higher rate limits.
    #[arg(long, env = "WIKIMEDIA_TOKEN", hide_env_values = true)]
    wikimedia_token: Option<String>,
    #[arg(long, env = "YOUTUBE_API_KEY", hide_env_values = true)]
    youtube_key: Option<String>,
    /// Max YouTube search calls per run (100 quota units each; default quota 10 000/day).
    #[arg(long, default_value_t = 90)]
    youtube_max_calls: usize,
    #[arg(long, env = "DISCOGS_TOKEN", hide_env_values = true)]
    discogs_token: Option<String>,
    /// Running API to reload after writing: a URL or host:port, e.g. http://localhost:8787
    #[arg(long, env = "APPARATUS_API")]
    api: Option<String>,
    #[arg(long, env = "APPARATUS_ADMIN_TOKEN", hide_env_values = true)]
    admin_token: Option<String>,
    #[arg(long, default_value = sources::wikipedia::DEFAULT_BASE)]
    wikipedia_base: String,
    #[arg(long, default_value = sources::youtube::DEFAULT_BASE)]
    youtube_base: String,
    #[arg(long, default_value = sources::discogs::DEFAULT_BASE)]
    discogs_base: String,
}

fn parse_period(s: &str) -> Result<Period, String> {
    s.parse()
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()))
        .init();
    let args = Args::parse();
    let opts = Options {
        config: Config::load(&args.config)?,
        current: current_month(),
        from: args.from,
        to: args.to,
        sources: args.sources,
        trends: args.trends,
        dry_run: args.dry_run,
        skip_collect: args.skip_collect,
        wikimedia_token: args.wikimedia_token.filter(|s| !s.is_empty()),
        youtube_key: args.youtube_key.filter(|s| !s.is_empty()),
        youtube_max_calls: args.youtube_max_calls,
        discogs_token: args.discogs_token.filter(|s| !s.is_empty()),
        discogs_spacing: Duration::from_millis(1100),
        wikipedia_base: args.wikipedia_base,
        youtube_base: args.youtube_base,
        discogs_base: args.discogs_base,
    };

    let pool = match args.database_url.as_deref().filter(|s| !s.is_empty()) {
        Some(url) => {
            let db = apparatus_server::db::Db::connect(url).await.context("connect DATABASE_URL")?;
            db.migrate().await.context("migrate")?;
            Some(db.pool().clone())
        }
        None if opts.dry_run => None,
        None => anyhow::bail!("DATABASE_URL is required unless --dry-run"),
    };

    let report = run(&opts, pool.as_ref()).await?;

    let mut per_metric: BTreeMap<&str, usize> = BTreeMap::new();
    for r in &report.readings {
        *per_metric.entry(r.metric.as_str()).or_default() += 1;
    }
    println!("readings collected: {}", report.readings.len());
    for (m, n) in &per_metric {
        println!("  {m:<22} {n}");
    }
    let mut latest: BTreeMap<&str, &apparatus_ingest::normalize::SeriesUpdate> = BTreeMap::new();
    for u in &report.updates {
        latest.insert(u.trend_id.as_str(), u);
    }
    println!("\n{:<22} {:<8} {:>7} {:>11}  sources", "trend", "latest", "niche", "mainstream");
    let fmt = |v: Option<f32>| v.map(|v| format!("{v:.1}")).unwrap_or_else(|| "–".into());
    for (id, u) in &latest {
        let src = [u.niche_source.as_str(), u.mainstream_source.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" / ");
        println!("{id:<22} {:<8} {:>7} {:>11}  {src}", u.period.to_string(), fmt(u.niche), fmt(u.mainstream));
    }
    for w in &report.warnings {
        println!("warning: {w}");
    }
    for e in &report.errors {
        println!("error:   {e}");
    }
    if opts.dry_run {
        println!("\ndry run: {} month-updates computed, nothing written", report.updates.len());
    } else {
        println!("\nsignals written: {}, skipped (no earlier value to carry): {}", report.written, report.skipped);
        if let (Some(api), Some(token)) = (args.api.as_deref(), args.admin_token.as_deref()) {
            match reload_api(api, token).await {
                Ok(()) => println!("API reloaded: {api}"),
                Err(e) => println!("warning: API reload failed: {e:#}"),
            }
        }
    }
    if report.readings.is_empty() && !report.errors.is_empty() {
        std::process::exit(1);
    }
    Ok(())
}
