use crate::components::*;
use crate::store::use_engine;
use crate::Route;
use dioxus::prelude::*;

#[component]
pub fn TrendPage(id: String) -> Element {
    let e = use_engine();
    let Some(d) = e.detail(&id) else {
        return rsx! {
            section { class: "page empty",
                span { class: "kicker", "NO SIGNAL" }
                h1 { "Unknown trend “{id}”" }
                Link { class: "btn", to: Route::Trends {}, "Browse all signals" }
            }
        };
    };
    let t = d.trend;
    let r = d.report;
    let m = r.metrics;
    let vel = fmt_velocity(m.velocity);
    let vc = velocity_class(m.velocity);
    let sat = m.saturation * 100.0;
    let window = match (r.stage.is_open(), r.forecast.window_closes) {
        (_, Some(p)) => format!("Forecast: mainstream saturation ≈ {}", p.short()),
        (true, None) => "Forecast: window stays open for the next 6 months".to_string(),
        (false, None) => "Window closed".to_string(),
    };
    let gradient = t.palette.join(", ");
    rsx! {
        article { class: "page trend",
            div { class: "trend-band", style: "background: linear-gradient(90deg, {gradient})" }
            div { class: "trend-head",
                div { class: "trend-kick",
                    DomainTag { domain: t.domain }
                    for g in t.genres.iter() {
                        span { key: "{g}", class: "genre", "{g}" }
                    }
                }
                h1 { "{t.name}" }
                p { class: "tagline big", "{t.tagline}" }
            }

            div { class: "verdict stage-bg-{r.stage.slug()}",
                StageBadge { stage: r.stage }
                p { "{r.stage.verdict()}" }
                span { class: "window", "{window}" }
            }

            div { class: "metrics",
                div { class: "metric hero-metric",
                    label { "UNDERGROUND INDEX" }
                    strong { "{m.underground:.0}" }
                    Meter { value: m.underground }
                    small { "niche × (1 − saturation)^1.5" }
                }
                div { class: "metric",
                    label { "NICHE SIGNAL" }
                    strong { "{m.niche:.0}" }
                    Meter { value: m.niche }
                }
                div { class: "metric",
                    label { "MAINSTREAM REACH" }
                    strong { "{m.mainstream:.0}" }
                    Meter { value: m.mainstream, tone: "muted" }
                }
                div { class: "metric",
                    label { "MOMENTUM" }
                    strong { class: "vel {vc}", "{vel}" }
                    small { "accel {m.acceleration:+.1}" }
                }
                div { class: "metric",
                    label { "SATURATION" }
                    strong { "{sat:.0}%" }
                    Meter { value: sat, tone: "alert" }
                }
                div { class: "metric",
                    label { "HEAT" }
                    strong { "{m.heat:.0}" }
                    Meter { value: m.heat, tone: "muted" }
                }
            }

            section { class: "block",
                div { class: "block-head",
                    h2 { "Signal history" }
                    span { "Monthly, normalised 0–100." }
                }
                SignalChart { history: t.signals.clone(), forecast: r.forecast.points.clone() }
            }

            div { class: "two-col",
                section { class: "block",
                    h2 { "Read" }
                    p { class: "body", "{t.description}" }
                    dl { class: "facts",
                        dt { "Where" }
                        dd { "{t.origin}" }
                        dt { "Roots" }
                        dd { "{t.roots}" }
                        dt { "Tags" }
                        dd {
                            for tag in t.tags.iter() {
                                span { key: "{tag}", class: "tag", "#{tag}" }
                            }
                        }
                    }
                }
                section { class: "block",
                    h2 { "Moodboard" }
                    Palette { colors: t.palette.clone(), big: true }
                    h3 { class: "sub", "Study these" }
                    ul { class: "refs",
                        for r in t.references.iter() {
                            li { key: "{r}", "{r}" }
                        }
                    }
                }
            }

            if !d.catalog.is_empty() {
                section { class: "block",
                    div { class: "block-head",
                        h2 { "Catalog" }
                        span { "Garments, records, objects and places that define it." }
                    }
                    div { class: "cat-grid",
                        for c in d.catalog {
                            div { key: "{c.id}", class: "cat",
                                span { class: "cat-kind", "{c.kind.label()}" }
                                h4 { "{c.title}" }
                                if c.creator.is_some() || c.year.is_some() {
                                    span { class: "cat-by",
                                        {c.creator.clone().unwrap_or_default()}
                                        if let Some(y) = c.year { " · {y}" }
                                    }
                                }
                                p { "{c.note}" }
                                if let Some(p) = c.price {
                                    span { class: "price", "{p.label()}" }
                                }
                            }
                        }
                    }
                }
            }

            if !d.scenes.is_empty() {
                section { class: "block",
                    h2 { "Part of" }
                    div { class: "chips",
                        for s in d.scenes {
                            Link { key: "{s.id}", class: "chip on", to: Route::Scenes {}, "✣ {s.name}" }
                        }
                    }
                }
            }

            div { class: "two-col",
                if !d.next_wave.is_empty() {
                    section { class: "block",
                        h2 { "Next wave" }
                        p { class: "hint", "If this one is getting crowded, go here." }
                        div { class: "minis",
                            for n in d.next_wave {
                                MiniChip { key: "{n.id}", t: n }
                            }
                        }
                    }
                }
                if !d.related.is_empty() {
                    section { class: "block",
                        h2 { "Adjacent" }
                        div { class: "minis",
                            for n in d.related {
                                MiniChip { key: "{n.id}", t: n }
                            }
                        }
                    }
                }
            }
        }
    }
}
