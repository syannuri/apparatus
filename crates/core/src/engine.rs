//! Query engine over an analysed dataset. Shared by the HTTP API and the apps
//! (which can run fully offline on the embedded dataset).

use crate::analysis::{analyze, Metrics, Stage, TrendReport};
use crate::model::{CatalogItem, CatalogKind, Dataset, Domain, Period, Scene, SignalPoint, Trend};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SortKey {
    /// Underground Index, highest first (default).
    #[default]
    Underground,
    /// Niche velocity, fastest first.
    Velocity,
    /// Overall heat.
    Heat,
    /// Mass-market saturation, most saturated first.
    Saturation,
    Name,
}

impl std::str::FromStr for SortKey {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s.trim().to_ascii_lowercase().as_str() {
            "underground" => SortKey::Underground,
            "velocity" => SortKey::Velocity,
            "heat" => SortKey::Heat,
            "saturation" => SortKey::Saturation,
            "name" => SortKey::Name,
            _ => return Err(format!("unknown sort `{s}`")),
        })
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct TrendQuery {
    pub domain: Option<Domain>,
    pub stage: Option<Stage>,
    pub q: Option<String>,
    #[serde(default)]
    pub sort: SortKey,
    pub limit: Option<usize>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct CatalogQuery {
    pub domain: Option<Domain>,
    pub kind: Option<CatalogKind>,
    pub trend: Option<String>,
    pub q: Option<String>,
}

/// Lightweight card for lists.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TrendSummary {
    pub id: String,
    pub name: String,
    pub domain: Domain,
    pub tagline: String,
    pub genres: Vec<String>,
    pub tags: Vec<String>,
    pub palette: Vec<String>,
    pub stage: Stage,
    pub metrics: Metrics,
    pub window_closes: Option<Period>,
    /// Niche signal over the last 12 months.
    pub spark: Vec<f32>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TrendDetail {
    pub trend: Trend,
    pub report: TrendReport,
    pub catalog: Vec<CatalogItem>,
    pub related: Vec<TrendSummary>,
    pub next_wave: Vec<TrendSummary>,
    pub scenes: Vec<Scene>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SoldOut {
    pub trend: TrendSummary,
    pub next_wave: Vec<TrendSummary>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SceneSummary {
    pub scene: Scene,
    pub trends: Vec<TrendSummary>,
    pub underground: f32,
    pub domains: Vec<Domain>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CatalogEntry {
    pub item: CatalogItem,
    pub trend_name: String,
    pub domain: Domain,
    pub stage: Stage,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DomainPulse {
    pub domain: Domain,
    pub trends: usize,
    pub open: usize,
    pub avg_underground: f32,
    /// Average niche / mainstream signal per month across the domain.
    pub series: Vec<SignalPoint>,
    pub top: Option<TrendSummary>,
}

pub struct Engine {
    dataset: Dataset,
    reports: HashMap<String, TrendReport>,
    index: HashMap<String, usize>,
}

impl Engine {
    pub fn new(dataset: Dataset) -> Self {
        let reports = dataset.trends.iter().map(|t| (t.id.clone(), analyze(t))).collect();
        let index = dataset.trends.iter().enumerate().map(|(i, t)| (t.id.clone(), i)).collect();
        Self { dataset, reports, index }
    }

    pub fn dataset(&self) -> &Dataset {
        &self.dataset
    }

    pub fn as_of(&self) -> Period {
        self.dataset.as_of
    }

    pub fn trend(&self, id: &str) -> Option<&Trend> {
        self.index.get(id).map(|&i| &self.dataset.trends[i])
    }

    pub fn report(&self, id: &str) -> Option<&TrendReport> {
        self.reports.get(id)
    }

    pub fn summary(&self, id: &str) -> Option<TrendSummary> {
        let t = self.trend(id)?;
        let r = self.report(id)?;
        Some(TrendSummary {
            id: t.id.clone(),
            name: t.name.clone(),
            domain: t.domain,
            tagline: t.tagline.clone(),
            genres: t.genres.clone(),
            tags: t.tags.clone(),
            palette: t.palette.clone(),
            stage: r.stage,
            metrics: r.metrics,
            window_closes: r.forecast.window_closes,
            spark: t.signals[t.signals.len().saturating_sub(12)..].iter().map(|p| p.niche).collect(),
        })
    }

    fn all_summaries(&self) -> impl Iterator<Item = TrendSummary> + '_ {
        self.dataset.trends.iter().filter_map(|t| self.summary(&t.id))
    }

    fn matches_text(t: &Trend, needle: &str) -> bool {
        let n = needle.to_lowercase();
        let hay = |s: &str| s.to_lowercase().contains(&n);
        hay(&t.name)
            || hay(&t.tagline)
            || hay(&t.description)
            || hay(&t.origin)
            || t.genres.iter().any(|g| hay(g))
            || t.tags.iter().any(|g| hay(g))
            || t.references.iter().any(|g| hay(g))
    }

    fn sort(list: &mut [TrendSummary], key: SortKey) {
        let by = |f: fn(&TrendSummary) -> f32| {
            move |a: &TrendSummary, b: &TrendSummary| f(b).total_cmp(&f(a))
        };
        match key {
            SortKey::Underground => list.sort_by(by(|s| s.metrics.underground)),
            SortKey::Velocity => list.sort_by(by(|s| s.metrics.velocity)),
            SortKey::Heat => list.sort_by(by(|s| s.metrics.heat)),
            SortKey::Saturation => list.sort_by(by(|s| s.metrics.saturation)),
            SortKey::Name => list.sort_by(|a, b| a.name.cmp(&b.name)),
        }
    }

    pub fn trends(&self, q: &TrendQuery) -> Vec<TrendSummary> {
        let needle = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
        let mut out: Vec<TrendSummary> = self
            .dataset
            .trends
            .iter()
            .filter(|t| q.domain.is_none_or(|d| t.domain == d))
            .filter(|t| needle.is_none_or(|n| Self::matches_text(t, n)))
            .filter_map(|t| self.summary(&t.id))
            .filter(|s| q.stage.is_none_or(|st| s.stage == st))
            .collect();
        Self::sort(&mut out, q.sort);
        if let Some(limit) = q.limit {
            out.truncate(limit);
        }
        out
    }

    /// What's surfacing: open trends ranked by underground strength and momentum.
    pub fn radar(&self, limit: usize) -> Vec<TrendSummary> {
        let score = |s: &TrendSummary| s.metrics.underground * (1.0 + s.metrics.velocity.max(0.0) / 5.0);
        let mut out: Vec<TrendSummary> = self.all_summaries().filter(|s| s.stage.is_open()).collect();
        out.sort_by(|a, b| score(b).total_cmp(&score(a)));
        out.truncate(limit);
        out
    }

    /// Where to go after a trend: open, related or same-domain, strongest underground first.
    pub fn next_wave(&self, id: &str, limit: usize) -> Vec<TrendSummary> {
        let Some(t) = self.trend(id) else { return vec![] };
        let score = |s: &TrendSummary| {
            s.metrics.underground + if t.related.contains(&s.id) { 25.0 } else { 0.0 }
        };
        let mut out: Vec<TrendSummary> = self
            .all_summaries()
            .filter(|s| s.id != t.id && s.stage.is_open())
            .filter(|s| s.domain == t.domain || t.related.contains(&s.id))
            .collect();
        out.sort_by(|a, b| score(b).total_cmp(&score(a)));
        out.truncate(limit);
        out
    }

    /// Trends absorbed by the mainstream (or abandoned), each with an exit route.
    pub fn sold_out(&self) -> Vec<SoldOut> {
        let mut out: Vec<SoldOut> = self
            .all_summaries()
            .filter(|s| matches!(s.stage, Stage::Saturated | Stage::Fading))
            .map(|s| SoldOut { next_wave: self.next_wave(&s.id, 3), trend: s })
            .collect();
        out.sort_by(|a, b| b.trend.metrics.saturation.total_cmp(&a.trend.metrics.saturation));
        out
    }

    pub fn detail(&self, id: &str) -> Option<TrendDetail> {
        let trend = self.trend(id)?.clone();
        Some(TrendDetail {
            report: self.report(id)?.clone(),
            catalog: self.dataset.catalog.iter().filter(|c| c.trend_id == id).cloned().collect(),
            related: trend.related.iter().filter_map(|r| self.summary(r)).collect(),
            next_wave: self.next_wave(id, 3),
            scenes: self
                .dataset
                .scenes
                .iter()
                .filter(|s| s.trend_ids.iter().any(|t| t == id))
                .cloned()
                .collect(),
            trend,
        })
    }

    pub fn catalog(&self, q: &CatalogQuery) -> Vec<CatalogEntry> {
        let needle = q.q.as_deref().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty());
        self.dataset
            .catalog
            .iter()
            .filter(|c| q.kind.is_none_or(|k| c.kind == k))
            .filter(|c| q.trend.as_deref().is_none_or(|t| c.trend_id == t))
            .filter_map(|c| {
                let t = self.trend(&c.trend_id)?;
                let r = self.report(&c.trend_id)?;
                if q.domain.is_some_and(|d| t.domain != d) {
                    return None;
                }
                if let Some(n) = &needle {
                    let hit = [c.title.as_str(), c.note.as_str(), c.creator.as_deref().unwrap_or(""), t.name.as_str()]
                        .iter()
                        .any(|s| s.to_lowercase().contains(n));
                    if !hit {
                        return None;
                    }
                }
                Some(CatalogEntry { item: c.clone(), trend_name: t.name.clone(), domain: t.domain, stage: r.stage })
            })
            .collect()
    }

    pub fn scene(&self, id: &str) -> Option<SceneSummary> {
        let scene = self.dataset.scenes.iter().find(|s| s.id == id)?;
        Some(self.scene_summary(scene))
    }

    fn scene_summary(&self, scene: &Scene) -> SceneSummary {
        let trends: Vec<TrendSummary> = scene.trend_ids.iter().filter_map(|t| self.summary(t)).collect();
        let underground = if trends.is_empty() {
            0.0
        } else {
            trends.iter().map(|t| t.metrics.underground).sum::<f32>() / trends.len() as f32
        };
        let mut domains: Vec<Domain> = trends.iter().map(|t| t.domain).collect();
        domains.sort();
        domains.dedup();
        SceneSummary { scene: scene.clone(), trends, underground, domains }
    }

    pub fn scenes(&self) -> Vec<SceneSummary> {
        let mut out: Vec<SceneSummary> = self.dataset.scenes.iter().map(|s| self.scene_summary(s)).collect();
        out.sort_by(|a, b| b.underground.total_cmp(&a.underground));
        out
    }

    /// Domain-level overview: averaged signal over time and the strongest open trend.
    pub fn pulse(&self) -> Vec<DomainPulse> {
        Domain::ALL
            .into_iter()
            .map(|domain| {
                let members: Vec<&Trend> = self.dataset.trends.iter().filter(|t| t.domain == domain).collect();
                let n = members.len().max(1) as f32;
                // Average by calendar month, over the trends that have data for it.
                let mut by_month: std::collections::BTreeMap<Period, (f32, f32, u32)> = Default::default();
                for t in &members {
                    for p in &t.signals {
                        let e = by_month.entry(p.period).or_default();
                        e.0 += p.niche;
                        e.1 += p.mainstream;
                        e.2 += 1;
                    }
                }
                let series = by_month
                    .into_iter()
                    .map(|(period, (sn, sm, c))| SignalPoint { period, niche: sn / c as f32, mainstream: sm / c as f32 })
                    .collect();
                let summaries: Vec<TrendSummary> = members.iter().filter_map(|t| self.summary(&t.id)).collect();
                let avg_underground = summaries.iter().map(|s| s.metrics.underground).sum::<f32>() / n;
                let top = summaries
                    .iter()
                    .filter(|s| s.stage.is_open())
                    .max_by(|a, b| a.metrics.underground.total_cmp(&b.metrics.underground))
                    .cloned();
                DomainPulse {
                    domain,
                    trends: summaries.len(),
                    open: summaries.iter().filter(|s| s.stage.is_open()).count(),
                    avg_underground,
                    series,
                    top,
                }
            })
            .collect()
    }
}
