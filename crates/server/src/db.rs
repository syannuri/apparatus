//! PostgreSQL persistence. The database is the source of truth; the in-memory
//! [`Engine`](apparatus_core::Engine) is rebuilt from it after every write.

use apparatus_core::{seed, CatalogItem, Dataset, Period, Scene, SignalPoint, Trend};
use sqlx::{postgres::PgPoolOptions, PgConnection, PgPool, Row};
use std::collections::HashMap;

pub type DbResult<T> = Result<T, sqlx::Error>;

#[derive(Clone)]
pub struct Db {
    pool: PgPool,
}

fn decode<T: std::str::FromStr<Err = String>>(column: &str, v: &str) -> DbResult<T> {
    v.parse().map_err(|e: String| sqlx::Error::ColumnDecode { index: column.into(), source: e.into() })
}

impl Db {
    pub async fn connect(url: &str) -> DbResult<Self> {
        let pool = PgPoolOptions::new().max_connections(10).connect(url).await?;
        Ok(Self { pool })
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Apply pending migrations from `crates/server/migrations` (embedded at compile time).
    pub async fn migrate(&self) -> Result<(), sqlx::migrate::MigrateError> {
        sqlx::migrate!("./migrations").run(&self.pool).await
    }

    pub async fn is_empty(&self) -> DbResult<bool> {
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM trends").fetch_one(&self.pool).await?;
        Ok(n == 0)
    }

    /// Upsert a whole dataset in one transaction (existing rows are updated, nothing is deleted).
    pub async fn import(&self, ds: &Dataset, signal_source: &str) -> DbResult<()> {
        let mut tx = self.pool.begin().await?;
        for (i, t) in ds.trends.iter().enumerate() {
            upsert_trend(&mut tx, t, Some(i as i32)).await?;
            upsert_signals(&mut tx, &t.id, &t.signals, signal_source).await?;
        }
        for (i, c) in ds.catalog.iter().enumerate() {
            upsert_catalog(&mut tx, c, Some(i as i32)).await?;
        }
        for (i, s) in ds.scenes.iter().enumerate() {
            upsert_scene(&mut tx, s, Some(i as i32)).await?;
        }
        sqlx::query(
            "INSERT INTO dataset_meta (singleton, source) VALUES (TRUE, $1)
             ON CONFLICT (singleton) DO UPDATE SET source = EXCLUDED.source, updated_at = now()",
        )
        .bind(&ds.source)
        .execute(&mut *tx)
        .await?;
        tx.commit().await
    }

    /// Read the full dataset back, in curated order.
    pub async fn load(&self) -> DbResult<Dataset> {
        let mut signals: HashMap<String, Vec<SignalPoint>> = HashMap::new();
        let mut as_of: Option<Period> = None;
        for r in sqlx::query("SELECT trend_id, period, niche, mainstream FROM signals ORDER BY trend_id, period")
            .fetch_all(&self.pool)
            .await?
        {
            let period: Period = decode("period", r.get::<&str, _>("period"))?;
            as_of = as_of.max(Some(period));
            signals.entry(r.get("trend_id")).or_default().push(SignalPoint {
                period,
                niche: r.get("niche"),
                mainstream: r.get("mainstream"),
            });
        }

        let trends = sqlx::query(
            "SELECT id, name, domain, genres, tagline, description, origin, roots, tags, refs, palette, related
             FROM trends ORDER BY position, id",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| {
            let id: String = r.get("id");
            Ok(Trend {
                signals: signals.remove(&id).unwrap_or_default(),
                domain: decode("domain", r.get::<&str, _>("domain"))?,
                name: r.get("name"),
                genres: r.get("genres"),
                tagline: r.get("tagline"),
                description: r.get("description"),
                origin: r.get("origin"),
                roots: r.get("roots"),
                tags: r.get("tags"),
                references: r.get("refs"),
                palette: r.get("palette"),
                related: r.get("related"),
                id,
            })
        })
        .collect::<DbResult<Vec<_>>>()?;

        let catalog = sqlx::query(
            "SELECT id, trend_id, kind, title, creator, year, note, price FROM catalog_items ORDER BY position, id",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| {
            Ok(CatalogItem {
                id: r.get("id"),
                trend_id: r.get("trend_id"),
                kind: decode("kind", r.get::<&str, _>("kind"))?,
                title: r.get("title"),
                creator: r.get("creator"),
                year: r.get::<Option<i32>, _>("year").map(|y| y as u16),
                note: r.get("note"),
                price: r.get::<Option<&str>, _>("price").map(|p| decode("price", p)).transpose()?,
            })
        })
        .collect::<DbResult<Vec<_>>>()?;

        let mut members: HashMap<String, Vec<String>> = HashMap::new();
        for r in sqlx::query("SELECT scene_id, trend_id FROM scene_trends ORDER BY scene_id, position")
            .fetch_all(&self.pool)
            .await?
        {
            members.entry(r.get("scene_id")).or_default().push(r.get("trend_id"));
        }
        let scenes = sqlx::query("SELECT id, name, manifesto, cities, palette FROM scenes ORDER BY position, id")
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|r| {
                let id: String = r.get("id");
                Scene {
                    trend_ids: members.remove(&id).unwrap_or_default(),
                    name: r.get("name"),
                    manifesto: r.get("manifesto"),
                    cities: r.get("cities"),
                    palette: r.get("palette"),
                    id,
                }
            })
            .collect();

        let source: Option<String> = sqlx::query_scalar("SELECT source FROM dataset_meta")
            .fetch_optional(&self.pool)
            .await?;

        Ok(Dataset {
            as_of: as_of.unwrap_or(seed::AS_OF),
            source: source.unwrap_or_default(),
            trends,
            catalog,
            scenes,
        })
    }

    /// Create or update a trend; its `signals` (if any) are upserted too.
    pub async fn put_trend(&self, t: &Trend, signal_source: &str) -> DbResult<()> {
        let mut tx = self.pool.begin().await?;
        upsert_trend(&mut tx, t, None).await?;
        upsert_signals(&mut tx, &t.id, &t.signals, signal_source).await?;
        tx.commit().await
    }

    pub async fn put_signals(&self, trend_id: &str, points: &[SignalPoint], source: &str) -> DbResult<()> {
        let mut tx = self.pool.begin().await?;
        upsert_signals(&mut tx, trend_id, points, source).await?;
        sqlx::query("UPDATE trends SET updated_at = now() WHERE id = $1").bind(trend_id).execute(&mut *tx).await?;
        tx.commit().await
    }

    pub async fn put_catalog(&self, c: &CatalogItem) -> DbResult<()> {
        let mut conn = self.pool.acquire().await?;
        upsert_catalog(&mut conn, c, None).await
    }

    pub async fn put_scene(&self, s: &Scene) -> DbResult<()> {
        let mut tx = self.pool.begin().await?;
        upsert_scene(&mut tx, s, None).await?;
        tx.commit().await
    }

    /// Returns whether a row was deleted.
    pub async fn delete(&self, table: Table, id: &str) -> DbResult<bool> {
        let sql = match table {
            Table::Trends => "DELETE FROM trends WHERE id = $1",
            Table::Catalog => "DELETE FROM catalog_items WHERE id = $1",
            Table::Scenes => "DELETE FROM scenes WHERE id = $1",
        };
        Ok(sqlx::query(sql).bind(id).execute(&self.pool).await?.rows_affected() > 0)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Table {
    Trends,
    Catalog,
    Scenes,
}

/// `position` = None keeps an existing row's position, or appends a new row at the end.
async fn upsert_trend(conn: &mut PgConnection, t: &Trend, position: Option<i32>) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO trends (id, name, domain, genres, tagline, description, origin, roots, tags, refs, palette, related, position)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12,
                 COALESCE($13, (SELECT COALESCE(MAX(position) + 1, 0) FROM trends)))
         ON CONFLICT (id) DO UPDATE SET
            name = EXCLUDED.name, domain = EXCLUDED.domain, genres = EXCLUDED.genres,
            tagline = EXCLUDED.tagline, description = EXCLUDED.description, origin = EXCLUDED.origin,
            roots = EXCLUDED.roots, tags = EXCLUDED.tags, refs = EXCLUDED.refs, palette = EXCLUDED.palette,
            related = EXCLUDED.related, position = COALESCE($13, trends.position), updated_at = now()",
    )
    .bind(&t.id)
    .bind(&t.name)
    .bind(t.domain.slug())
    .bind(&t.genres)
    .bind(&t.tagline)
    .bind(&t.description)
    .bind(&t.origin)
    .bind(&t.roots)
    .bind(&t.tags)
    .bind(&t.references)
    .bind(&t.palette)
    .bind(&t.related)
    .bind(position)
    .execute(conn)
    .await?;
    Ok(())
}

async fn upsert_signals(conn: &mut PgConnection, trend_id: &str, points: &[SignalPoint], source: &str) -> DbResult<()> {
    if points.is_empty() {
        return Ok(());
    }
    let periods: Vec<String> = points.iter().map(|p| p.period.to_string()).collect();
    let niche: Vec<f32> = points.iter().map(|p| p.niche).collect();
    let mainstream: Vec<f32> = points.iter().map(|p| p.mainstream).collect();
    sqlx::query(
        "INSERT INTO signals (trend_id, period, niche, mainstream, source, niche_source, mainstream_source)
         SELECT $1, p, n, m, $5, $5, $5 FROM UNNEST($2::text[], $3::real[], $4::real[]) AS x(p, n, m)
         ON CONFLICT (trend_id, period) DO UPDATE SET
            niche = EXCLUDED.niche, mainstream = EXCLUDED.mainstream, source = EXCLUDED.source,
            niche_source = EXCLUDED.source, mainstream_source = EXCLUDED.source, recorded_at = now()",
    )
    .bind(trend_id)
    .bind(&periods)
    .bind(&niche)
    .bind(&mainstream)
    .bind(source)
    .execute(conn)
    .await?;
    Ok(())
}

async fn upsert_catalog(conn: &mut PgConnection, c: &CatalogItem, position: Option<i32>) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO catalog_items (id, trend_id, kind, title, creator, year, note, price, position)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8,
                 COALESCE($9, (SELECT COALESCE(MAX(position) + 1, 0) FROM catalog_items)))
         ON CONFLICT (id) DO UPDATE SET
            trend_id = EXCLUDED.trend_id, kind = EXCLUDED.kind, title = EXCLUDED.title,
            creator = EXCLUDED.creator, year = EXCLUDED.year, note = EXCLUDED.note, price = EXCLUDED.price,
            position = COALESCE($9, catalog_items.position), updated_at = now()",
    )
    .bind(&c.id)
    .bind(&c.trend_id)
    .bind(c.kind.slug())
    .bind(&c.title)
    .bind(&c.creator)
    .bind(c.year.map(i32::from))
    .bind(&c.note)
    .bind(c.price.map(|p| p.slug()))
    .bind(position)
    .execute(conn)
    .await?;
    Ok(())
}

async fn upsert_scene(conn: &mut PgConnection, s: &Scene, position: Option<i32>) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO scenes (id, name, manifesto, cities, palette, position)
         VALUES ($1, $2, $3, $4, $5, COALESCE($6, (SELECT COALESCE(MAX(position) + 1, 0) FROM scenes)))
         ON CONFLICT (id) DO UPDATE SET
            name = EXCLUDED.name, manifesto = EXCLUDED.manifesto, cities = EXCLUDED.cities,
            palette = EXCLUDED.palette, position = COALESCE($6, scenes.position), updated_at = now()",
    )
    .bind(&s.id)
    .bind(&s.name)
    .bind(&s.manifesto)
    .bind(&s.cities)
    .bind(&s.palette)
    .bind(position)
    .execute(&mut *conn)
    .await?;
    sqlx::query("DELETE FROM scene_trends WHERE scene_id = $1").bind(&s.id).execute(&mut *conn).await?;
    let positions: Vec<i32> = (0..s.trend_ids.len() as i32).collect();
    sqlx::query(
        "INSERT INTO scene_trends (scene_id, trend_id, position)
         SELECT $1, t, p FROM UNNEST($2::text[], $3::int[]) AS x(t, p)",
    )
    .bind(&s.id)
    .bind(&s.trend_ids)
    .bind(&positions)
    .execute(&mut *conn)
    .await?;
    Ok(())
}
