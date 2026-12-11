# AppAratus

> Trend intelligence for people who leave before it gets popular.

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

1. `crates/ingest` worker that writes the dataset JSON on a schedule.
2. Niche sources: Bandcamp tag pages, Discogs marketplace/wantlist counts, Reddit /
   forum mention counts, RA / small-venue line-ups, Grailed / Vinted resale listings.
3. Mainstream sources: Google Trends, Spotify/Apple chart presence, fast-fashion
   catalogue keyword counts, mainstream-press mentions, short-video hashtag volume.
4. Per-source normalisation (rolling percentile → 0–100), weighted blend per series;
   write monthly points with `PUT /api/admin/trends/{id}/signals?source=<source>`.
5. ~~Persist history in PostgreSQL~~ ✓ done; next: keep raw per-source readings in their own table.
6. Editor UI for curators to add trends, references and catalog items; user
   accounts, saved trends and alerts when a followed trend's window starts closing.
