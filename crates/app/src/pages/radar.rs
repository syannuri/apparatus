use crate::components::*;
use crate::store::use_engine;
use crate::Route;
use dioxus::prelude::*;
use undercurrent_core::Stage;

#[component]
pub fn Radar() -> Element {
    let e = use_engine();
    let radar = e.radar(8);
    let pulse = e.pulse();
    let all = e.trends(&Default::default());
    let open = all.iter().filter(|t| t.stage.is_open()).count();
    let sold = all.iter().filter(|t| t.stage == Stage::Saturated).count();
    let mut closing: Vec<_> = all.iter().filter(|t| t.window_closes.is_some()).cloned().collect();
    closing.sort_by_key(|t| t.window_closes);
    let as_of = e.as_of().short();
    let seeds: Vec<_> = all.iter().filter(|t| t.stage == Stage::Seed).cloned().collect();
    rsx! {
        section { class: "hero",
            span { class: "kicker", "SIGNAL REPORT · {as_of}" }
            h1 {
                "What's surfacing "
                em { "before" }
                " it's everywhere."
            }
            p { class: "lede",
                "Fashion, music, art, culture and subculture — tracked month by month, from the first basement show to the fast-fashion rack. Follow early. Leave on time."
            }
            div { class: "stats",
                div { strong { "{all.len()}" } span { "signals tracked" } }
                div { strong { class: "acid", "{open}" } span { "windows open" } }
                div { strong { "{closing.len()}" } span { "closing soon" } }
                div { strong { class: "alert", "{sold}" } span { "sold out" } }
            }
        }

        section { class: "block",
            div { class: "block-head",
                h2 { "The Radar" }
                span { "Ranked by Underground Index × momentum. Only open windows." }
            }
            div { class: "rows",
                for (i, t) in radar.into_iter().enumerate() {
                    RadarRow { key: "{t.id}", rank: i + 1, t }
                }
            }
            Link { class: "more", to: Route::Trends {}, "All signals →" }
        }

        section { class: "block",
            div { class: "block-head",
                h2 { "Pulse by field" }
                span { "Average underground vs mainstream signal, last 36 months." }
            }
            div { class: "pulse",
                for p in pulse {
                    div { key: "{p.domain.slug()}", class: "pulse-tile",
                        div { class: "pulse-top",
                            DomainTag { domain: p.domain }
                            span { "{p.domain.label()}" }
                        }
                        DualSpark { series: p.series.clone() }
                        div { class: "pulse-meta",
                            span { "{p.open}/{p.trends} open" }
                            span { "UG avg {p.avg_underground:.0}" }
                        }
                        if let Some(top) = p.top {
                            Link { class: "pulse-top-trend", to: Route::TrendPage { id: top.id.clone() },
                                "↗ {top.name}"
                            }
                        }
                    }
                }
            }
        }

        if !closing.is_empty() {
            section { class: "block warn",
                div { class: "block-head",
                    h2 { "Closing windows" }
                    span { "Forecast says the mainstream crosses the saturation line soon. Get in now or skip it." }
                }
                div { class: "grid",
                    for t in closing {
                        TrendCard { key: "{t.id}", t }
                    }
                }
            }
        }

        if !seeds.is_empty() {
            section { class: "block",
                div { class: "block-head",
                    h2 { "Seeds" }
                    span { "Barely measurable. Watch quietly." }
                }
                div { class: "grid",
                    for t in seeds {
                        TrendCard { key: "{t.id}", t }
                    }
                }
            }
        }
    }
}
