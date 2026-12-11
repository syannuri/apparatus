//! Reusable building blocks: charts, badges, meters, cards.

use crate::Route;
use dioxus::prelude::*;
use undercurrent_core::{analysis::SATURATION_LINE, Domain, SignalPoint, Stage, TrendSummary};

pub fn fmt_velocity(v: f32) -> String {
    if v > 0.3 {
        format!("▲ {v:.1}/mo")
    } else if v < -0.3 {
        format!("▼ {:.1}/mo", v.abs())
    } else {
        "■ flat".into()
    }
}

pub fn velocity_class(v: f32) -> &'static str {
    if v > 0.3 {
        "up"
    } else if v < -0.3 {
        "down"
    } else {
        "flat"
    }
}

#[component]
pub fn StageBadge(stage: Stage) -> Element {
    rsx! { span { class: "stage stage-{stage.slug()}", "{stage.label()}" } }
}

#[component]
pub fn DomainTag(domain: Domain) -> Element {
    rsx! { span { class: "dtag d-{domain.slug()}", "{domain.code()}" } }
}

#[component]
pub fn Meter(value: f32, #[props(default = "".to_string())] tone: String) -> Element {
    let v = value.clamp(0.0, 100.0);
    rsx! {
        div { class: "meter {tone}",
            div { class: "meter-fill", style: "width:{v:.0}%" }
        }
    }
}

#[component]
pub fn Palette(colors: Vec<String>, #[props(default = false)] big: bool) -> Element {
    rsx! {
        div { class: if big { "palette big" } else { "palette" },
            for c in colors {
                span { key: "{c}", style: "background:{c}", title: "{c}" }
            }
        }
    }
}

/// Minimal line of the last months of niche signal.
#[component]
pub fn Spark(values: Vec<f32>) -> Element {
    let n = values.len().max(2) as f32 - 1.0;
    let pts: Vec<String> = values
        .iter()
        .enumerate()
        .map(|(i, v)| format!("{:.1},{:.1}", i as f32 / n * 100.0, 30.0 - v / 100.0 * 28.0))
        .collect();
    let points = pts.join(" ");
    rsx! {
        svg { class: "spark", view_box: "0 0 100 30", preserve_aspect_ratio: "none",
            polyline { points: "{points}" }
        }
    }
}

/// Niche vs mainstream history with a dashed forecast and the saturation line.
#[component]
pub fn SignalChart(history: Vec<SignalPoint>, forecast: Vec<SignalPoint>) -> Element {
    let (w, h) = (900.0_f32, 300.0_f32);
    let (pl, pr, pt, pb) = (30.0_f32, 10.0_f32, 12.0_f32, 26.0_f32);
    let all: Vec<SignalPoint> = history.iter().chain(forecast.iter()).copied().collect();
    let total = all.len().max(2);
    let x = move |i: usize| pl + (w - pl - pr) * i as f32 / (total - 1) as f32;
    let y = move |v: f32| pt + (h - pt - pb) * (1.0 - v / 100.0);
    let line = |pts: &[(usize, f32)]| {
        pts.iter()
            .enumerate()
            .map(|(k, (i, v))| format!("{}{:.1},{:.1}", if k == 0 { 'M' } else { 'L' }, x(*i), y(*v)))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let hist_n: Vec<(usize, f32)> = history.iter().enumerate().map(|(i, p)| (i, p.niche)).collect();
    let hist_m: Vec<(usize, f32)> = history.iter().enumerate().map(|(i, p)| (i, p.mainstream)).collect();
    let split = history.len().saturating_sub(1);
    let fc = |f: fn(&SignalPoint) -> f32| -> Vec<(usize, f32)> {
        history
            .last()
            .map(|p| (split, f(p)))
            .into_iter()
            .chain(forecast.iter().enumerate().map(|(k, p)| (split + 1 + k, f(p))))
            .collect()
    };
    let niche_path = line(&hist_n);
    let main_path = line(&hist_m);
    let fc_niche = line(&fc(|p| p.niche));
    let fc_main = line(&fc(|p| p.mainstream));
    let area = format!("{niche_path} L{:.1},{:.1} L{:.1},{:.1} Z", x(split), y(0.0), x(0), y(0.0));
    let sat_y = y(SATURATION_LINE);
    let split_x = x(split);
    let ticks: Vec<(f32, String)> = all
        .iter()
        .enumerate()
        .filter(|(_, p)| p.period.month == 1 || p.period.month == 7)
        .map(|(i, p)| (x(i), p.period.short()))
        .collect();
    let grid = [0.0_f32, 25.0, 50.0, 75.0, 100.0];
    rsx! {
        div { class: "chart-wrap",
            svg { class: "chart", view_box: "0 0 {w} {h}",
                for g in grid {
                    g { key: "{g}",
                        line { class: "grid", x1: "{pl}", x2: "{w - pr}", y1: "{y(g)}", y2: "{y(g)}" }
                        text { class: "axis", x: "0", y: "{y(g) + 3.0}", "{g:.0}" }
                    }
                }
                for (tx, label) in ticks {
                    text { key: "{label}", class: "axis", x: "{tx}", y: "{h - 6.0}", text_anchor: "middle", "{label}" }
                }
                rect { class: "future", x: "{split_x}", y: "{pt}", width: "{w - pr - split_x}", height: "{h - pt - pb}" }
                line { class: "sat", x1: "{pl}", x2: "{w - pr}", y1: "{sat_y}", y2: "{sat_y}" }
                text { class: "axis sat-label", x: "{w - pr - 4.0}", y: "{sat_y - 5.0}", text_anchor: "end", "MAINSTREAM SATURATION" }
                path { class: "area-niche", d: "{area}" }
                path { class: "l-main", d: "{main_path}" }
                path { class: "l-niche", d: "{niche_path}" }
                path { class: "l-main fc", d: "{fc_main}" }
                path { class: "l-niche fc", d: "{fc_niche}" }
                text { class: "axis now", x: "{split_x + 4.0}", y: "{pt + 10.0}", "NOW → FORECAST" }
            }
            div { class: "legend",
                span { class: "k-niche", "Underground signal" }
                span { class: "k-main", "Mainstream reach" }
                span { class: "k-fc", "Forecast (6 mo)" }
            }
        }
    }
}

/// Two-line mini chart for domain overviews.
#[component]
pub fn DualSpark(series: Vec<SignalPoint>) -> Element {
    let n = series.len().max(2) as f32 - 1.0;
    let pts = |f: fn(&SignalPoint) -> f32| {
        series
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{:.1},{:.1}", i as f32 / n * 100.0, 40.0 - f(p) / 100.0 * 38.0))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let niche = pts(|p| p.niche);
    let main = pts(|p| p.mainstream);
    rsx! {
        svg { class: "dual", view_box: "0 0 100 40", preserve_aspect_ratio: "none",
            polyline { class: "m", points: "{main}" }
            polyline { class: "n", points: "{niche}" }
        }
    }
}

#[component]
pub fn TrendCard(t: TrendSummary) -> Element {
    let m = t.metrics;
    let vc = velocity_class(m.velocity);
    let vel = fmt_velocity(m.velocity);
    rsx! {
        Link { class: "card", to: Route::TrendPage { id: t.id.clone() },
            div { class: "card-top",
                DomainTag { domain: t.domain }
                StageBadge { stage: t.stage }
            }
            h3 { "{t.name}" }
            p { class: "tagline", "{t.tagline}" }
            Palette { colors: t.palette.clone() }
            div { class: "card-metrics",
                div {
                    label { "UNDERGROUND" }
                    strong { "{m.underground:.0}" }
                    Meter { value: m.underground }
                }
                div {
                    label { "MAINSTREAM" }
                    strong { "{m.mainstream:.0}" }
                    Meter { value: m.mainstream, tone: "muted" }
                }
            }
            div { class: "card-foot",
                span { class: "vel {vc}", "{vel}" }
                Spark { values: t.spark.clone() }
            }
            if let Some(p) = t.window_closes {
                div { class: "closing", "WINDOW CLOSES ≈ {p.short()}" }
            }
        }
    }
}

/// Compact ranked row used on the radar.
#[component]
pub fn RadarRow(rank: usize, t: TrendSummary) -> Element {
    let m = t.metrics;
    let vc = velocity_class(m.velocity);
    let vel = fmt_velocity(m.velocity);
    rsx! {
        Link { class: "row", to: Route::TrendPage { id: t.id.clone() },
            span { class: "rank", "{rank:02}" }
            div { class: "row-main",
                div { class: "row-title",
                    DomainTag { domain: t.domain }
                    strong { "{t.name}" }
                }
                span { class: "row-tag", "{t.tagline}" }
            }
            StageBadge { stage: t.stage }
            div { class: "row-ug",
                span { "{m.underground:.0}" }
                Meter { value: m.underground }
            }
            span { class: "vel {vc}", "{vel}" }
            Spark { values: t.spark.clone() }
        }
    }
}

#[component]
pub fn MiniChip(t: TrendSummary) -> Element {
    rsx! {
        Link { class: "mini", to: Route::TrendPage { id: t.id.clone() },
            span { class: "dot stage-{t.stage.slug()}" }
            "{t.name}"
            em { "{t.metrics.underground:.0}" }
        }
    }
}

#[component]
pub fn PageHead(kicker: String, title: String, sub: String) -> Element {
    rsx! {
        header { class: "page-head",
            span { class: "kicker", "{kicker}" }
            h1 { "{title}" }
            p { "{sub}" }
        }
    }
}
