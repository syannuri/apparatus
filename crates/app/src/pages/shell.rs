use crate::{store::use_store, Route};
use dioxus::prelude::*;

const NAV: [(&str, &str); 6] = [
    ("Radar", "◉"),
    ("Trends", "≋"),
    ("Scenes", "✣"),
    ("Catalog", "▤"),
    ("Sold Out", "✕"),
    ("Manifesto", "¶"),
];

fn nav_route(label: &str) -> Route {
    match label {
        "Trends" => Route::Trends {},
        "Scenes" => Route::Scenes {},
        "Catalog" => Route::Catalog {},
        "Sold Out" => Route::SoldOut {},
        "Manifesto" => Route::Manifesto {},
        _ => Route::Radar {},
    }
}

#[component]
pub fn Shell() -> Element {
    let store = use_store();
    let (as_of, source, ticker) = {
        let s = store.read();
        let e = &s.engine;
        let ticker: Vec<(String, String, String, String)> = e
            .radar(12)
            .into_iter()
            .chain(e.sold_out().into_iter().map(|s| s.trend))
            .map(|t| {
                (
                    t.id.clone(),
                    t.name.to_uppercase(),
                    t.stage.slug().to_string(),
                    format!("{} · UG {:.0}", t.stage.label().to_uppercase(), t.metrics.underground),
                )
            })
            .collect();
        (e.as_of().short(), s.source_label(), ticker)
    };
    let current = use_route::<Route>();
    rsx! {
        div { class: "grain" }
        header { class: "top",
            Link { class: "logo", to: Route::Radar {},
                span { class: "logo-mark", "≈" }
                "UNDER"
                em { "current" }
            }
            nav { class: "nav",
                for (label, icon) in NAV {
                    Link {
                        key: "{label}",
                        to: nav_route(label),
                        class: if std::mem::discriminant(&current) == std::mem::discriminant(&nav_route(label)) { "on" } else { "" },
                        span { class: "ico", "{icon}" }
                        span { class: "lbl", "{label}" }
                    }
                }
            }
            div { class: "status",
                span { class: "pulse-dot" }
                "DATA → {as_of} · {source}"
            }
        }
        div { class: "ticker",
            div { class: "ticker-track",
                for round in 0..2 {
                    for (id, name, stage, meta) in ticker.clone() {
                        Link { key: "{round}-{id}", to: Route::TrendPage { id: id.clone() },
                            span { class: "dot stage-{stage}" }
                            b { "{name}" }
                            i { "{meta}" }
                        }
                    }
                }
            }
        }
        main { class: "main", Outlet::<Route> {} }
        footer { class: "foot",
            span { "UNDERCURRENT — trend intelligence for people who leave before it gets popular." }
            span { "Built in Rust · Web · iOS · Android" }
        }
    }
}

#[component]
pub fn NotFound(segments: Vec<String>) -> Element {
    let path = segments.join("/");
    rsx! {
        section { class: "page empty",
            span { class: "kicker", "404 / NO SIGNAL" }
            h1 { "Nothing at /{path}" }
            p { "Either it's too underground to exist yet, or it never did." }
            Link { class: "btn", to: Route::Radar {}, "Back to the radar" }
        }
    }
}
