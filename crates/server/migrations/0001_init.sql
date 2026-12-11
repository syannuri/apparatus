-- AppAratus core schema.
-- Periods are stored as 'YYYY-MM' text (sortable, same format as the API).

CREATE TABLE trends (
    id          TEXT PRIMARY KEY CHECK (id ~ '^[a-z0-9][a-z0-9-]*$'),
    name        TEXT NOT NULL,
    domain      TEXT NOT NULL CHECK (domain IN ('fashion', 'music', 'art', 'culture', 'subculture')),
    genres      TEXT[] NOT NULL DEFAULT '{}',
    tagline     TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    origin      TEXT NOT NULL DEFAULT '',
    roots       TEXT NOT NULL DEFAULT '',
    tags        TEXT[] NOT NULL DEFAULT '{}',
    refs        TEXT[] NOT NULL DEFAULT '{}',
    palette     TEXT[] NOT NULL DEFAULT '{}',
    -- Soft links to other trend ids (unknown ids are ignored by the engine).
    related     TEXT[] NOT NULL DEFAULT '{}',
    position    INTEGER NOT NULL DEFAULT 0,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX trends_domain_idx ON trends (domain);

-- One row per trend per month. Re-recording a month overwrites it.
CREATE TABLE signals (
    trend_id    TEXT NOT NULL REFERENCES trends (id) ON DELETE CASCADE,
    period      TEXT NOT NULL CHECK (period ~ '^[0-9]{4}-(0[1-9]|1[0-2])$'),
    niche       REAL NOT NULL CHECK (niche BETWEEN 0 AND 100),
    mainstream  REAL NOT NULL CHECK (mainstream BETWEEN 0 AND 100),
    -- Where the point came from: 'model', 'api', 'bandcamp', 'google-trends', ...
    source      TEXT NOT NULL DEFAULT 'model',
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (trend_id, period)
);
CREATE INDEX signals_period_idx ON signals (period);

CREATE TABLE catalog_items (
    id          TEXT PRIMARY KEY,
    trend_id    TEXT NOT NULL REFERENCES trends (id) ON DELETE CASCADE,
    kind        TEXT NOT NULL CHECK (kind IN ('garment', 'label', 'record', 'artist', 'artwork', 'film', 'reading', 'object', 'place')),
    title       TEXT NOT NULL,
    creator     TEXT,
    year        INTEGER CHECK (year BETWEEN 0 AND 9999),
    note        TEXT NOT NULL DEFAULT '',
    price       TEXT CHECK (price IN ('thrift', 'mid', 'investment', 'archive')),
    position    INTEGER NOT NULL DEFAULT 0,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX catalog_items_trend_idx ON catalog_items (trend_id);

CREATE TABLE scenes (
    id          TEXT PRIMARY KEY CHECK (id ~ '^[a-z0-9][a-z0-9-]*$'),
    name        TEXT NOT NULL,
    manifesto   TEXT NOT NULL DEFAULT '',
    cities      TEXT[] NOT NULL DEFAULT '{}',
    palette     TEXT[] NOT NULL DEFAULT '{}',
    position    INTEGER NOT NULL DEFAULT 0,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE scene_trends (
    scene_id    TEXT NOT NULL REFERENCES scenes (id) ON DELETE CASCADE,
    trend_id    TEXT NOT NULL REFERENCES trends (id) ON DELETE CASCADE,
    position    INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (scene_id, trend_id)
);

-- Single-row table with dataset-level metadata.
CREATE TABLE dataset_meta (
    singleton   BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton),
    source      TEXT NOT NULL DEFAULT '',
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
