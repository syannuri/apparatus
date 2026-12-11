//! Database reads and writes for ingest.

use crate::normalize::SeriesUpdate;
use crate::sources::Reading;
use anyhow::Result;
use apparatus_core::Period;
use sqlx::{PgPool, Row};

pub async fn trend_ids(pool: &PgPool) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar("SELECT id FROM trends ORDER BY id").fetch_all(pool).await?)
}

pub async fn save_readings(pool: &PgPool, readings: &[Reading]) -> Result<u64> {
    let mut tx = pool.begin().await?;
    let mut n = 0;
    for r in readings {
        n += sqlx::query(
            "INSERT INTO source_readings (trend_id, metric, period, value, query) VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (trend_id, metric, period) DO UPDATE SET
                value = EXCLUDED.value, query = EXCLUDED.query, collected_at = now()",
        )
        .bind(&r.trend_id)
        .bind(&r.metric)
        .bind(r.period.to_string())
        .bind(r.value)
        .bind(&r.query)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    }
    tx.commit().await?;
    Ok(n)
}

/// All stored readings, optionally for some trends only.
pub async fn load_readings(pool: &PgPool, trends: &[String]) -> Result<Vec<Reading>> {
    let rows = sqlx::query(
        "SELECT trend_id, metric, period, value, query FROM source_readings
         WHERE cardinality($1::text[]) = 0 OR trend_id = ANY($1)
         ORDER BY trend_id, metric, period",
    )
    .bind(trends)
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|r| {
            Ok(Reading {
                trend_id: r.get("trend_id"),
                metric: r.get("metric"),
                period: r.get::<&str, _>("period").parse::<Period>().map_err(anyhow::Error::msg)?,
                value: r.get("value"),
                query: r.get("query"),
            })
        })
        .collect()
}

/// Write measured values into `signals`. A series without a new value keeps its stored
/// value, or — for a month that has no row yet — carries the latest earlier value forward
/// (marked `carried`). Months that would need a value that does not exist are skipped.
/// Returns (written, skipped).
pub async fn write_signals(pool: &PgPool, updates: &[SeriesUpdate]) -> Result<(u64, u64)> {
    let mut tx = pool.begin().await?;
    let (mut written, mut skipped) = (0, 0);
    for u in updates {
        let n = sqlx::query(
            "INSERT INTO signals (trend_id, period, niche, mainstream, source, niche_source, mainstream_source)
             SELECT $1, $2,
                    COALESCE($3::real, prev.niche), COALESCE($4::real, prev.mainstream), 'ingest',
                    CASE WHEN $3::real IS NULL THEN 'carried' ELSE $5 END,
                    CASE WHEN $4::real IS NULL THEN 'carried' ELSE $6 END
             FROM (SELECT 1) AS one
             LEFT JOIN LATERAL (
                 SELECT niche, mainstream FROM signals
                 WHERE trend_id = $1 AND period <= $2 ORDER BY period DESC LIMIT 1
             ) AS prev ON TRUE
             WHERE COALESCE($3::real, prev.niche) IS NOT NULL AND COALESCE($4::real, prev.mainstream) IS NOT NULL
             ON CONFLICT (trend_id, period) DO UPDATE SET
                niche = COALESCE($3::real, signals.niche),
                mainstream = COALESCE($4::real, signals.mainstream),
                niche_source = CASE WHEN $3::real IS NULL THEN signals.niche_source ELSE $5 END,
                mainstream_source = CASE WHEN $4::real IS NULL THEN signals.mainstream_source ELSE $6 END,
                source = 'ingest', recorded_at = now()",
        )
        .bind(&u.trend_id)
        .bind(u.period.to_string())
        .bind(u.niche)
        .bind(u.mainstream)
        .bind(&u.niche_source)
        .bind(&u.mainstream_source)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if n > 0 {
            written += 1;
        } else {
            skipped += 1;
        }
    }
    sqlx::query(
        "UPDATE dataset_meta SET updated_at = now(),
            source = 'Editorial content hand-written. Monthly signals: measured where source_readings exist (see signals.niche_source / mainstream_source), modelled lifecycle curves elsewhere.'",
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((written, skipped))
}
