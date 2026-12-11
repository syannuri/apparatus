//! # apparatus-core
//!
//! Shared by the HTTP API (`apparatus-server`) and the Web / Mobile app
//! (`apparatus-app`), so every client computes exactly the same analysis —
//! and the app can run fully offline on the embedded dataset.

pub mod analysis;
pub mod engine;
pub mod model;
pub mod seed;

pub use analysis::{Metrics, Stage, TrendReport};
pub use engine::*;
pub use model::*;

/// Engine over the embedded curated dataset.
pub fn embedded() -> Engine {
    Engine::new(seed::dataset())
}

#[cfg(test)]
mod integrity {
    use super::*;
    use std::collections::{BTreeMap, HashSet};

    #[test]
    fn references_resolve() {
        let ds = seed::dataset();
        let ids: HashSet<&str> = ds.trends.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids.len(), ds.trends.len(), "duplicate trend ids");
        for t in &ds.trends {
            for r in &t.related {
                assert!(ids.contains(r.as_str()), "{} → unknown related {r}", t.id);
            }
            assert_eq!(t.signals.len(), 36);
            assert_eq!(t.signals.last().unwrap().period, ds.as_of);
        }
        let mut cat = HashSet::new();
        for c in &ds.catalog {
            assert!(ids.contains(c.trend_id.as_str()), "catalog {} → unknown trend", c.id);
            assert!(cat.insert(c.id.as_str()), "duplicate catalog id {}", c.id);
        }
        for s in &ds.scenes {
            for t in &s.trend_ids {
                assert!(ids.contains(t.as_str()), "scene {} → unknown trend {t}", s.id);
            }
        }
    }

    #[test]
    fn stages_cover_the_lifecycle() {
        let e = embedded();
        let mut by_stage: BTreeMap<Stage, Vec<String>> = BTreeMap::new();
        for t in &e.dataset().trends {
            let r = e.report(&t.id).unwrap();
            let m = r.metrics;
            println!(
                "{:<22} {:<9} niche {:>5.1} ms {:>5.1} v {:>5.2} ug {:>5.1} closes {:?}",
                t.id, r.stage.label(), m.niche, m.mainstream, m.velocity, m.underground,
                r.forecast.window_closes.map(|p| p.to_string())
            );
            by_stage.entry(r.stage).or_default().push(t.id.clone());
        }
        for st in Stage::ALL {
            assert!(by_stage.contains_key(&st), "no trend in stage {:?}", st);
        }
    }

    #[test]
    fn engine_queries() {
        let e = embedded();
        let radar = e.radar(5);
        assert_eq!(radar.len(), 5);
        assert!(radar.iter().all(|s| s.stage.is_open()));
        let sold = e.sold_out();
        assert!(!sold.is_empty());
        assert!(sold.iter().all(|s| s.next_wave.iter().all(|n| n.stage.is_open())));
        let music = e.trends(&TrendQuery { domain: Some(Domain::Music), ..Default::default() });
        assert!(music.iter().all(|t| t.domain == Domain::Music));
        assert!(music.windows(2).all(|w| w[0].metrics.underground >= w[1].metrics.underground));
        let hits = e.trends(&TrendQuery { q: Some("JAKARTA".into()), ..Default::default() });
        assert!(hits.iter().any(|t| t.id == "funkot"));
        let d = e.detail("nugaze").unwrap();
        assert!(!d.catalog.is_empty() && !d.scenes.is_empty());
        let records = e.catalog(&CatalogQuery { kind: Some(CatalogKind::Record), ..Default::default() });
        assert!(records.iter().all(|c| c.item.kind == CatalogKind::Record));
        assert_eq!(e.pulse().len(), 5);
        // Pulse is aligned by calendar month even when one trend has an extra month.
        let mut ds = seed::dataset();
        let funkot = ds.trends.iter_mut().find(|t| t.id == "funkot").unwrap();
        funkot.signals.push(SignalPoint { period: Period::new(2027, 1), niche: 90.0, mainstream: 10.0 });
        let pulse = Engine::new(ds).pulse();
        let music = pulse.iter().find(|p| p.domain == Domain::Music).unwrap();
        let last = music.series.last().unwrap();
        assert_eq!(last.period, Period::new(2027, 1));
        assert_eq!(last.niche, 90.0, "only funkot has January");
        assert_eq!(music.series[music.series.len() - 2].period, Period::new(2026, 12));
        let json = serde_json::to_string(e.dataset()).unwrap();
        let back: Dataset = serde_json::from_str(&json).unwrap();
        assert_eq!(&back, e.dataset());
    }
}
