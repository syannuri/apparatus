# AppAratus

> Trend intelligence for people who leave before it gets popular.

**Live web app:** https://syannuri.github.io/apparatus/ — static build on GitHub Pages,
running offline on the embedded dataset (no API / database there).

AppAratus tracks fashion, music, art, culture and subculture month by month —
from the first basement show to the fast-fashion rack — and tells you whether a
signal is still worth following or already sold out. English UI, editorial /
anti-mainstream visual language. **100 % Rust**: one shared analysis engine, one
REST API, one UI codebase for Web, Android, iOS and desktop.

## Architecture

```
crates/
├── core/    apparatus-core   domain model · curated dataset · analysis engine (no I/O, compiles to wasm)
├── server/  apparatus-server REST API (axum) + PostgreSQL (sqlx) + serves the built web app
├── ingest/  apparatus-ingest  collects real signals (Wikipedia, YouTube, Discogs) into PostgreSQL
└── app/     apparatus-app    UI (Dioxus 0.7): web · android · ios · desktop
```

- The **app is offline-first**: it embeds the dataset and runs the same `core`
  engine locally. If built with `APPARATUS_API=<url>`, it syncs
  `GET /api/dataset` on launch and recomputes everything on-device.
- The **server** stores everything in **PostgreSQL** when `DATABASE_URL` is set
  (migrations run on start, an empty database is seeded). Without it, the server
  runs read-only in memory from the embedded set or `APPARATUS_DATA=path.json`.

## Database (PostgreSQL)

Schema: `crates/server/migrations/0001_init.sql`, applied automatically on start.

| Table | Holds |
|---|---|
| `trends` | editorial fields, genres/tags/references/palette (`TEXT[]`), soft `related` links, display `position` |
| `signals` | one row per trend per month (`'YYYY-MM'`): `niche`, `mainstream` (0–100, checked), `source`, `recorded_at` |
| `catalog_items` | catalog entries, FK → `trends` |
| `scenes`, `scene_trends` | constellations and their ordered members |
| `dataset_meta` | dataset-level provenance note |

Deleting a trend cascades to its signals, catalog items and scene memberships.
After every write the in-memory analysis engine is rebuilt from the database,
so `as_of`, stages and forecasts always reflect the stored data.

```bash
docker compose up -d                       # or any PostgreSQL 14+
cp .env.example .env && set -a && . ./.env && set +a
cargo run -p apparatus-server --release    # migrates + seeds on first start
```

### Admin API (writes)

Enabled when both `DATABASE_URL` and `APPARATUS_ADMIN_TOKEN` are set. Send
`Authorization: Bearer $APPARATUS_ADMIN_TOKEN`. Bodies use the same JSON shapes
as the read API. `?source=` labels where signal points came from (default `api`).

| Endpoint | Description |
|---|---|
| `PUT /api/admin/trends/{id}` | create/update a trend (+ any `signals` in the body) |
| `PUT /api/admin/trends/{id}/signals?source=bandcamp` | upsert monthly points `[{"period":"2027-01","niche":40,"mainstream":5}]` |
| `DELETE /api/admin/trends/{id}` | delete trend (cascades) |
| `PUT` / `DELETE /api/admin/catalog/{id}` | catalog item |
| `PUT` / `DELETE /api/admin/scenes/{id}` | scene with ordered `trend_ids` |
| `POST /api/admin/import?source=...` | upsert a whole dataset JSON |
| `POST /api/admin/reload` | rebuild the engine from the database |

```bash
curl -X PUT "localhost:8787/api/admin/trends/funkot/signals?source=manual" \
  -H "Authorization: Bearer $APPARATUS_ADMIN_TOKEN" -H "content-type: application/json" \
  -d '[{"period":"2027-01","niche":71,"mainstream":4}]'
```

Invalid values (signal outside 0–100, unknown domain/kind, catalog item for a
missing trend) are rejected by database constraints with HTTP 400.

## Analysis model

Each trend has two monthly series, normalised 0–100:

| Series | Meaning |
|---|---|
| `niche` | attention inside the core community — forums, Bandcamp tags, zines, small-venue line-ups, archive resale |
| `mainstream` | mass-market capture — fast-fashion SKUs, chart/playlist placement, mainstream press, viral short-video volume |

| Metric | Definition |
|---|---|
| Underground Index | `niche × (1 − saturation)^1.5` — high when the core cares and the mass market doesn't |
| Momentum | least-squares slope of the last 6 months (points / month) |
| Acceleration | slope of last 3 months − slope of the 3 before |
| Stage | Seed → Emerging → Rising → Peaking → Sold Out (mainstream ≥ 60) / Fading |
| Forecast | 6-month damped projection (momentum decays 12 %/month) |
| Window closes | first forecast month where mainstream crosses 60 |
| Next wave | open trends that are related or in the same field, ranked by Underground Index |

## Real data ingestion (`apparatus-ingest`)

```
external APIs ──► source_readings (raw, per metric) ──► normalise (log scale → 0–100) ──► signals ──► API reload
```

| Source | Metric | Series | Key | Granularity |
|---|---|---|---|---|
| Wikimedia Pageviews API | `wikipedia_pageviews` — monthly views of mapped English Wikipedia articles | mainstream | none (optional `WIKIMEDIA_TOKEN`) | monthly, full backfill |
| YouTube Data API v3 `search.list` | `youtube_videos` — videos published in the month for a query (YouTube's estimate) | mainstream | `YOUTUBE_API_KEY` | monthly; 100 quota units per call |
| Discogs `database/search` | `discogs_releases_ytd` — releases with the style dated this year, snapshotted monthly; the month-to-month increase is the signal | niche | `DISCOGS_TOKEN` | needs two monthly runs |

- **Mapping & scales:** `crates/ingest/sources.toml` maps each trend to Wikipedia
  articles, YouTube queries and Discogs styles, and sets each metric's `floor`
  (scores 0) and `ceiling` (scores 100). Curators edit this file by pull request.
- **Only measured series change.** If a month has a new mainstream value but no
  niche value, the stored niche value stays. A brand-new month carries the
  previous value forward and labels it `carried`.
- **Provenance:** every `signals` row records `niche_source` / `mainstream_source`
  (`model`, `api`, `carried`, or the ingest metrics used). Raw values stay in
  `source_readings` so scores can be recomputed after recalibrating.
- Requests identify themselves with a `User-Agent` naming this repository
  (Wikimedia and Discogs require one). Discogs calls are spaced to its
  60 requests/minute limit. The YouTube key is sent as a header, not in the URL.
  When Wikimedia answers HTTP 429, the run stops calling it.

```bash
cargo run -p apparatus-ingest -- --dry-run                         # collect + show scores, write nothing
cargo run -p apparatus-ingest -- --source wikipedia --from 2024-01 # backfill Wikipedia history
cargo run -p apparatus-ingest                                      # monthly run (last complete month)
cargo run -p apparatus-ingest -- --skip-collect                    # re-score stored readings after editing sources.toml
```

Schedule the monthly run (e.g. cron on the 2nd of each month) with
`DATABASE_URL`, the keys, and `APPARATUS_API` + `APPARATUS_ADMIN_TOKEN` so the
running server reloads. **Calibrate first:** the default `floor` / `ceiling`
values are guesses; compare a dry run with your sense of each trend before writing.

**Known limits:** Wikipedia views measure general awareness, so long-established
genres (e.g. shoegaze, hardcore punk) score higher than their *current* trend
heat. Trends without a specific article are left to other sources. Shared
cloud IPs are frequently rate-limited by Wikimedia; run ingest from your own
machine or server.

## Screens

Radar (ranked open signals, pulse per field, closing windows, seeds) · Trends
(filter by field / stage, sort, search) · Trend detail (verdict, metrics, signal
chart + forecast, moodboard, references, catalog, scenes, next wave) · Scenes
(cross-domain constellations) · Catalog (garments, labels, records, artists,
films, reading, objects, places) · Sold Out (saturated trends + exit routes) ·
Manifesto (methodology + data provenance).

## Run it

Requirements: Rust (stable), `rustup target add wasm32-unknown-unknown`,
Dioxus CLI `cargo install dioxus-cli@0.7.10 --locked` (or `cargo binstall dioxus-cli@0.7.10`).
Keep the `dx` version equal to the `dioxus` crate version in `Cargo.lock`.

```bash
cargo test --workspace --exclude apparatus-app   # engine + API tests
```

PostgreSQL integration tests (each creates and drops its own throwaway database;
skipped when the variable is unset):

```bash
TEST_DATABASE_URL=postgres://apparatus:apparatus@localhost:5432/apparatus cargo test -p apparatus-server
```

```bash
cd crates/app && dx serve --platform web            # web app with hot reload, offline dataset
```

```bash
cargo run -p apparatus-server                    # API on http://localhost:8787/api
```

Production web build served by the API on one port:

```bash
cd crates/app && dx build --platform web --release && cd ../..
APPARATUS_STATIC=target/dx/apparatus-app/release/web/public cargo run -p apparatus-server --release
```

### Deployment

- **GitHub Pages** (`.github/workflows/pages.yml`): every push to `main` builds the
  web app with `--base-path <repo>` and publishes it. One-time setup:
  *Settings → Pages → Source: GitHub Actions*. `404.html` is a copy of
  `index.html` so deep links such as `/apparatus/trend/funkot` work.
- **CI** (`.github/workflows/ci.yml`): runs all tests against a PostgreSQL
  service container and checks the app compiles to wasm.
- **Render** (`render.yaml` + `Dockerfile`): API server, PostgreSQL and the monthly
  ingest job. See below.

### Deploy the API on Render

1. Render dashboard → **New → Blueprint** → choose this repository → **Apply**.
   This creates `apparatus-db` (PostgreSQL 16), `apparatus-api` (web service) and
   `apparatus-ingest` (cron job, 2nd of each month), all in Singapore.
   Check the plans in `render.yaml` against https://render.com/pricing first: the free
   database is temporary, free web services sleep when idle, cron jobs are paid.
2. When `apparatus-api` is live, open `https://<service>.onrender.com/api/health`;
   it should show `"storage":"postgres"` and 34 trends.
3. Point the web app at it: GitHub → *Settings → Secrets and variables → Actions →
   Variables* → `APPARATUS_API` = `https://<service>.onrender.com`, then re-run the
   *Deploy web app to GitHub Pages* workflow. The app starts on its embedded
   data and switches to the API's data when it answers (Manifesto shows `LIVE SYNC`).
4. Optional data sources: set `YOUTUBE_API_KEY` and `DISCOGS_TOKEN` on
   `apparatus-ingest`. Runs start in **dry-run** (`APPARATUS_INGEST_DRY_RUN=true`):
   use *Trigger Run*, read the scores in the logs, tune `sources.toml`, then set it
   to `false` so runs write to the database and reload the API.

The admin token is generated by Render (`APPARATUS_ADMIN_TOKEN` on `apparatus-api`);
the ingest job receives it automatically.

Mobile (needs Android SDK/NDK or Xcode on your machine):

```bash
cd crates/app && dx serve --platform android
```

```bash
cd crates/app && dx serve --platform ios
```

Point an app at a server: `APPARATUS_API=https://your-host dx build --platform android`.

### API

| Endpoint | Description |
|---|---|
| `GET /api/health` | status, storage (`postgres` / `memory`), counts |
| `GET /api/dataset` | full dataset (what the apps sync) |
| `GET /api/radar?limit=10` | open trends ranked by underground × momentum |
| `GET /api/pulse` | per-field averaged series + top open trend |
| `GET /api/trends?domain=&stage=&q=&sort=underground\|velocity\|heat\|saturation\|name&limit=` | filtered list |
| `GET /api/trends/{id}` | detail: trend, report, catalog, related, next wave, scenes |
| `GET /api/trends/{id}/next` | exit routes |
| `GET /api/sold-out` | saturated / fading trends with exit routes |
| `GET /api/scenes`, `GET /api/scenes/{id}` | constellations |
| `GET /api/catalog?domain=&kind=&trend=&q=` | catalog search |

## Data — read this

The starter set (34 trends, 73 catalog entries, 6 scenes) has **hand-written
editorial content** but **modelled signals**: each trend's monthly series is
generated from a lifecycle curve (`crates/core/src/seed.rs`). It shows how the
product works; it is not a measurement of the world. The app says so on the
Manifesto screen.

### Data roadmap (to make the signals real)

1. ~~`crates/ingest` worker~~ ✓ Wikipedia, YouTube, Discogs.
2. More niche sources (official APIs only): Reddit subreddit activity (OAuth), Last.fm
   tag reach, Discogs wantlists, small-venue line-ups.
3. More mainstream sources: chart presence, fast-fashion catalogue keyword counts,
   mainstream-press mentions.
4. Per-source normalisation (rolling percentile → 0–100), weighted blend per series;
   write monthly points with `PUT /api/admin/trends/{id}/signals?source=<source>`.
5. ~~Persist history in PostgreSQL~~ ✓ done; next: keep raw per-source readings in their own table.
6. Editor UI for curators to add trends, references and catalog items; user
   accounts, saved trends and alerts when a followed trend's window starts closing.
