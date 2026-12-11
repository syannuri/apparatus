-- Raw readings from external sources, before normalisation.
CREATE TABLE source_readings (
    trend_id     TEXT NOT NULL REFERENCES trends (id) ON DELETE CASCADE,
    -- e.g. 'wikipedia_pageviews', 'youtube_videos', 'discogs_releases_ytd'
    metric       TEXT NOT NULL,
    period       TEXT NOT NULL CHECK (period ~ '^[0-9]{4}-(0[1-9]|1[0-2])$'),
    value        DOUBLE PRECISION NOT NULL CHECK (value >= 0),
    -- What was queried: article titles, search terms, styles.
    query        TEXT NOT NULL DEFAULT '',
    collected_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (trend_id, metric, period)
);
CREATE INDEX source_readings_metric_idx ON source_readings (metric, period);

-- Provenance per series: 'model', 'api', 'carried' or the ingest metrics that produced it.
ALTER TABLE signals ADD COLUMN niche_source TEXT;
ALTER TABLE signals ADD COLUMN mainstream_source TEXT;
UPDATE signals SET niche_source = source, mainstream_source = source;
ALTER TABLE signals ALTER COLUMN niche_source SET NOT NULL;
ALTER TABLE signals ALTER COLUMN mainstream_source SET NOT NULL;
ALTER TABLE signals ALTER COLUMN niche_source SET DEFAULT 'model';
ALTER TABLE signals ALTER COLUMN mainstream_source SET DEFAULT 'model';
