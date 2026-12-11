//! Raw readings → 0–100 scores per series and month.

use crate::config::{Config, Kind, Series};
use crate::sources::Reading;
use apparatus_core::Period;
use std::collections::BTreeMap;

/// Log-scale score: `floor` → 0, `ceiling` → 100.
pub fn log_score(value: f64, floor: f64, ceiling: f64) -> f64 {
    if value <= floor {
        0.0
    } else if value >= ceiling {
        100.0
    } else {
        100.0 * (value / floor).ln() / (ceiling / floor).ln()
    }
}

/// Monthly amounts from raw readings of one metric for one trend.
pub fn monthly_values(kind: Kind, raw: &BTreeMap<Period, f64>) -> BTreeMap<Period, f64> {
    match kind {
        Kind::Flow => raw.clone(),
        Kind::YtdSnapshot => raw
            .iter()
            .filter_map(|(&p, &v)| {
                if p.month == 1 {
                    // A January snapshot covers releases dated this year so far.
                    Some((p, v))
                } else {
                    // Needs last month's snapshot; totals can shrink when entries are edited.
                    raw.get(&p.add_months(-1)).map(|prev| (p, (v - prev).max(0.0)))
                }
            })
            .collect(),
    }
}

/// New values for one trend and month. `None` leaves that series untouched.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesUpdate {
    pub trend_id: String,
    pub period: Period,
    pub niche: Option<f32>,
    pub mainstream: Option<f32>,
    /// Metrics that produced each value, e.g. `wikipedia_pageviews+youtube_videos`.
    pub niche_source: String,
    pub mainstream_source: String,
}

#[derive(Default)]
struct Acc {
    weighted: f64,
    weight: f64,
    metrics: Vec<String>,
}

impl Acc {
    fn value(&self) -> Option<f32> {
        (self.weight > 0.0).then(|| (self.weighted / self.weight) as f32)
    }
}

/// Score every reading and blend metrics per series. Only months in `from..=to` are returned;
/// readings before `from` are still used to derive month-to-month differences.
pub fn normalise(cfg: &Config, readings: &[Reading], from: Period, to: Period) -> Vec<SeriesUpdate> {
    let mut raw: BTreeMap<(&str, &str), BTreeMap<Period, f64>> = BTreeMap::new();
    for r in readings {
        raw.entry((r.trend_id.as_str(), r.metric.as_str())).or_default().insert(r.period, r.value);
    }
    let mut acc: BTreeMap<(String, Period), (Acc, Acc)> = BTreeMap::new();
    for ((trend, metric), series) in &raw {
        let Some(m) = cfg.metrics.get(*metric) else { continue };
        for (period, v) in monthly_values(m.kind, series) {
            if period < from || period > to {
                continue;
            }
            let slot = acc.entry((trend.to_string(), period)).or_default();
            let a = if m.series == Series::Niche { &mut slot.0 } else { &mut slot.1 };
            a.weighted += m.weight * log_score(v, m.floor, m.ceiling);
            a.weight += m.weight;
            a.metrics.push(metric.to_string());
        }
    }
    acc.into_iter()
        .map(|((trend_id, period), (n, m))| SeriesUpdate {
            trend_id,
            period,
            niche: n.value(),
            mainstream: m.value(),
            niche_source: n.metrics.join("+"),
            mainstream_source: m.metrics.join("+"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(trend: &str, metric: &str, y: i32, m: u8, v: f64) -> Reading {
        Reading { trend_id: trend.into(), metric: metric.into(), period: Period::new(y, m), value: v, query: String::new() }
    }

    const CFG: &str = r#"
        [metrics.views]
        series = "mainstream"
        floor = 10
        ceiling = 1000
        [metrics.videos]
        series = "mainstream"
        weight = 3
        floor = 10
        ceiling = 1000
        [metrics.releases]
        series = "niche"
        kind = "ytd_snapshot"
        floor = 1
        ceiling = 100
    "#;

    #[test]
    fn log_scale() {
        assert_eq!(log_score(5.0, 10.0, 1000.0), 0.0);
        assert_eq!(log_score(5000.0, 10.0, 1000.0), 100.0);
        assert!((log_score(100.0, 10.0, 1000.0) - 50.0).abs() < 1e-9);
    }

    #[test]
    fn ytd_snapshots_become_monthly_increments() {
        let raw: BTreeMap<Period, f64> = [
            (Period::new(2026, 10), 40.0),
            (Period::new(2026, 11), 55.0),
            (Period::new(2026, 12), 50.0), // an entry was removed: clamp at 0
            (Period::new(2027, 1), 7.0),   // new year: snapshot itself
            (Period::new(2027, 3), 30.0),  // February missing: no value
        ]
        .into();
        let m = monthly_values(Kind::YtdSnapshot, &raw);
        assert_eq!(m.get(&Period::new(2026, 10)), None);
        assert_eq!(m[&Period::new(2026, 11)], 15.0);
        assert_eq!(m[&Period::new(2026, 12)], 0.0);
        assert_eq!(m[&Period::new(2027, 1)], 7.0);
        assert_eq!(m.get(&Period::new(2027, 3)), None);
    }

    #[test]
    fn blends_by_weight_and_keeps_series_apart() {
        let cfg = Config::parse(CFG).unwrap();
        let readings = vec![
            r("a", "views", 2026, 11, 100.0),    // score 50, weight 1
            r("a", "videos", 2026, 11, 1000.0),  // score 100, weight 3
            r("a", "releases", 2026, 10, 1.0),
            r("a", "releases", 2026, 11, 11.0),  // +10 → score 50
            r("a", "unknown_metric", 2026, 11, 5.0),
            r("b", "views", 2026, 9, 1000.0),    // outside range
        ];
        let out = normalise(&cfg, &readings, Period::new(2026, 10), Period::new(2026, 11));
        assert_eq!(out.len(), 1);
        let u = &out[0];
        assert_eq!((u.trend_id.as_str(), u.period), ("a", Period::new(2026, 11)));
        assert!((u.mainstream.unwrap() - 87.5).abs() < 1e-4);
        assert!((u.niche.unwrap() - 50.0).abs() < 1e-4);
        assert_eq!(u.mainstream_source, "videos+views");
        assert_eq!(u.niche_source, "releases");
    }
}
