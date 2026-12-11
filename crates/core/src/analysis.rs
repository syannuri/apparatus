//! Per-trend analytics: momentum, saturation, the Underground Index,
//! lifecycle stage and a short-range forecast with a "window closes" date.

use crate::model::{Period, SignalPoint, Trend};
use serde::{Deserialize, Serialize};

/// Mainstream reach (0‥100) above which a trend counts as absorbed by the mass market.
pub const SATURATION_LINE: f32 = 60.0;
/// How many months the forecast projects.
pub const FORECAST_MONTHS: i32 = 6;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// A handful of obsessives. Barely measurable.
    Seed,
    /// Growing inside the niche, invisible outside it.
    Emerging,
    /// Spilling over: early press, first resale spikes.
    Rising,
    /// Max cultural heat; mainstream is circling.
    Peaking,
    /// Absorbed by the mass market.
    Saturated,
    /// The core has moved on.
    Fading,
}

impl Stage {
    pub const ALL: [Stage; 6] = [
        Stage::Seed,
        Stage::Emerging,
        Stage::Rising,
        Stage::Peaking,
        Stage::Saturated,
        Stage::Fading,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Stage::Seed => "Seed",
            Stage::Emerging => "Emerging",
            Stage::Rising => "Rising",
            Stage::Peaking => "Peaking",
            Stage::Saturated => "Sold Out",
            Stage::Fading => "Fading",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Stage::Seed => "seed",
            Stage::Emerging => "emerging",
            Stage::Rising => "rising",
            Stage::Peaking => "peaking",
            Stage::Saturated => "saturated",
            Stage::Fading => "fading",
        }
    }

    pub fn verdict(self) -> &'static str {
        match self {
            Stage::Seed => "Only the obsessives know. Watch, don't post.",
            Stage::Emerging => "The best moment to get in. Dig, collect, build your own take.",
            Stage::Rising => "Spilling over. Commit now or wait for the next mutation.",
            Stage::Peaking => "Max heat. Remix it — don't copy it.",
            Stage::Saturated => "The algorithm has it. Retire it or subvert it.",
            Stage::Fading => "The core has left. Archive it; revival in ~15 years.",
        }
    }

    /// Is it still worth adopting from an anti-mainstream point of view?
    pub fn is_open(self) -> bool {
        matches!(self, Stage::Seed | Stage::Emerging | Stage::Rising)
    }
}

impl std::str::FromStr for Stage {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Stage::ALL
            .into_iter()
            .find(|x| x.slug().eq_ignore_ascii_case(s.trim()) || x.label().eq_ignore_ascii_case(s.trim()))
            .ok_or_else(|| format!("unknown stage `{s}`"))
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// Latest niche signal, 0‥100.
    pub niche: f32,
    /// Latest mainstream signal, 0‥100.
    pub mainstream: f32,
    /// Niche points per month over the last 6 months.
    pub velocity: f32,
    /// Mainstream points per month over the last 6 months.
    pub mainstream_velocity: f32,
    /// Change of niche velocity: last 3 months vs the 3 before.
    pub acceleration: f32,
    /// Share of mass-market capture, 0‥1.
    pub saturation: f32,
    /// Underground Index, 0‥100: strong in the niche, weak in the mainstream.
    pub underground: f32,
    /// Overall cultural heat, 0‥100.
    pub heat: f32,
    /// Highest niche signal ever observed.
    pub niche_peak: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Forecast {
    pub points: Vec<SignalPoint>,
    /// First forecast month in which mainstream crosses [`SATURATION_LINE`].
    pub window_closes: Option<Period>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TrendReport {
    pub id: String,
    pub stage: Stage,
    pub metrics: Metrics,
    pub forecast: Forecast,
}

/// Least-squares slope of evenly spaced samples.
pub fn slope(ys: &[f32]) -> f32 {
    let n = ys.len() as f32;
    if ys.len() < 2 {
        return 0.0;
    }
    let mean_x = (n - 1.0) / 2.0;
    let mean_y = ys.iter().sum::<f32>() / n;
    let (mut num, mut den) = (0.0, 0.0);
    for (i, y) in ys.iter().enumerate() {
        let dx = i as f32 - mean_x;
        num += dx * (y - mean_y);
        den += dx * dx;
    }
    if den == 0.0 {
        0.0
    } else {
        num / den
    }
}

fn tail<F: Fn(&SignalPoint) -> f32>(s: &[SignalPoint], n: usize, f: F) -> Vec<f32> {
    s[s.len().saturating_sub(n)..].iter().map(f).collect()
}

pub fn metrics(signals: &[SignalPoint]) -> Metrics {
    let last = signals.last().copied().unwrap_or(SignalPoint {
        period: Period::new(1970, 1),
        niche: 0.0,
        mainstream: 0.0,
    });
    let velocity = slope(&tail(signals, 6, |p| p.niche));
    let mainstream_velocity = slope(&tail(signals, 6, |p| p.mainstream));
    let acceleration = if signals.len() >= 6 {
        let n = signals.len();
        let recent: Vec<f32> = signals[n - 3..].iter().map(|p| p.niche).collect();
        let before: Vec<f32> = signals[n - 6..n - 3].iter().map(|p| p.niche).collect();
        slope(&recent) - slope(&before)
    } else {
        0.0
    };
    let saturation = (last.mainstream / 100.0).clamp(0.0, 1.0);
    let underground = (last.niche * (1.0 - saturation).powf(1.5)).clamp(0.0, 100.0);
    let heat = (last.niche * 0.55 + last.mainstream * 0.25 + velocity.max(0.0) * 6.0
        + mainstream_velocity.max(0.0) * 3.0)
        .clamp(0.0, 100.0);
    let niche_peak = signals.iter().map(|p| p.niche).fold(0.0, f32::max);
    Metrics {
        niche: last.niche,
        mainstream: last.mainstream,
        velocity,
        mainstream_velocity,
        acceleration,
        saturation,
        underground,
        heat,
        niche_peak,
    }
}

pub fn classify(m: &Metrics) -> Stage {
    if m.mainstream >= SATURATION_LINE {
        Stage::Saturated
    } else if m.velocity < -1.0 && m.niche < m.niche_peak * 0.85 {
        Stage::Fading
    } else if m.niche < 25.0 {
        Stage::Seed
    } else if m.saturation < 0.2 {
        Stage::Emerging
    } else if m.saturation < 0.45 && m.velocity > 0.3 {
        Stage::Rising
    } else {
        Stage::Peaking
    }
}

/// Damped linear projection: momentum decays 12 % per month.
pub fn forecast(signals: &[SignalPoint], m: &Metrics) -> Forecast {
    let Some(last) = signals.last().copied() else {
        return Forecast { points: vec![], window_closes: None };
    };
    let mut points = Vec::with_capacity(FORECAST_MONTHS as usize);
    let (mut niche, mut mainstream) = (last.niche, last.mainstream);
    let mut damp = 1.0;
    let mut window_closes = None;
    for k in 1..=FORECAST_MONTHS {
        damp *= 0.88;
        niche = (niche + m.velocity * damp).clamp(0.0, 100.0);
        mainstream = (mainstream + m.mainstream_velocity * damp).clamp(0.0, 100.0);
        let period = last.period.add_months(k);
        if window_closes.is_none() && last.mainstream < SATURATION_LINE && mainstream >= SATURATION_LINE {
            window_closes = Some(period);
        }
        points.push(SignalPoint { period, niche, mainstream });
    }
    Forecast { points, window_closes }
}

pub fn analyze(trend: &Trend) -> TrendReport {
    let m = metrics(&trend.signals);
    TrendReport {
        id: trend.id.clone(),
        stage: classify(&m),
        forecast: forecast(&trend.signals, &m),
        metrics: m,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(niche: &[f32], mainstream: &[f32]) -> Vec<SignalPoint> {
        niche
            .iter()
            .zip(mainstream)
            .enumerate()
            .map(|(i, (n, m))| SignalPoint {
                period: Period::new(2026, 1).add_months(i as i32),
                niche: *n,
                mainstream: *m,
            })
            .collect()
    }

    #[test]
    fn slope_is_exact_for_lines() {
        assert!((slope(&[1.0, 3.0, 5.0, 7.0]) - 2.0).abs() < 1e-6);
        assert_eq!(slope(&[4.0]), 0.0);
    }

    #[test]
    fn emerging_trend_has_high_underground_index() {
        let s = series(&[30., 36., 42., 48., 54., 60.], &[2., 3., 4., 5., 6., 8.]);
        let m = metrics(&s);
        assert_eq!(classify(&m), Stage::Emerging);
        assert!(m.underground > 50.0);
        assert!(m.velocity > 5.0);
    }

    #[test]
    fn saturated_trend_is_sold_out() {
        let s = series(&[70., 66., 60., 55., 50., 45.], &[50., 60., 68., 74., 80., 85.]);
        let r = metrics(&s);
        assert_eq!(classify(&r), Stage::Saturated);
        assert!(r.underground < 5.0);
    }

    #[test]
    fn fading_trend_without_mainstream() {
        let s = series(&[80., 74., 66., 58., 50., 42.], &[20., 20., 19., 18., 18., 17.]);
        assert_eq!(classify(&metrics(&s)), Stage::Fading);
    }

    #[test]
    fn forecast_detects_window_closing() {
        let s = series(&[60., 62., 64., 66., 68., 70.], &[30., 36., 42., 48., 52., 56.]);
        let m = metrics(&s);
        let f = forecast(&s, &m);
        assert_eq!(f.points.len(), FORECAST_MONTHS as usize);
        assert_eq!(f.window_closes, Some(Period::new(2026, 7)));
    }
}
