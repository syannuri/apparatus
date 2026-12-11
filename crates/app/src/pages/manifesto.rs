use crate::components::*;
use crate::store::{use_store, Source, API_BASE};
use dioxus::prelude::*;
use undercurrent_core::{analysis::SATURATION_LINE, Stage};

#[component]
pub fn Manifesto() -> Element {
    let store = use_store();
    let (source, provenance, n) = {
        let s = store.read();
        let ds = s.engine.dataset();
        let src = match &s.source {
            Source::Embedded => "Embedded dataset (offline-first).".to_string(),
            Source::Remote(u) => format!("Synced from {u}."),
            Source::Offline(e) => format!("Sync with {} failed ({e}); using embedded dataset.", API_BASE.unwrap_or("?")),
        };
        (src, ds.source.clone(), (ds.trends.len(), ds.catalog.len(), ds.scenes.len()))
    };
    rsx! {
        article { class: "page manifesto-page",
            PageHead {
                kicker: "MANIFESTO",
                title: "Early is a practice, not a pose.",
                sub: "UNDERCURRENT tracks how culture moves from basements to billboards — so you can find things while they still mean something, and let go when they stop.",
            }
            div { class: "two-col",
                section { class: "block",
                    h2 { "How we read a signal" }
                    p { class: "body",
                        "Every trend carries two monthly series, normalised 0–100. "
                        b { "Underground signal" }
                        " measures attention inside the core community — forums, Bandcamp tags, zines, small-venue line-ups, archive resale. "
                        b { "Mainstream reach" }
                        " measures mass-market capture — fast-fashion SKUs, chart and playlist placement, mainstream press, viral short-video volume."
                    }
                    ul { class: "refs",
                        li { b { "Underground Index" } " = niche × (1 − saturation)^1.5. High when the core cares and the mass market doesn't." }
                        li { b { "Momentum" } " = least-squares slope of the last six months, in points per month." }
                        li { b { "Forecast" } " = six-month damped projection; momentum decays 12 % per month." }
                        li { b { "Window closes" } " = first forecast month where mainstream reach crosses {SATURATION_LINE:.0}." }
                    }
                }
                section { class: "block",
                    h2 { "Lifecycle" }
                    div { class: "stages",
                        for s in Stage::ALL {
                            div { key: "{s.slug()}", class: "stage-row",
                                StageBadge { stage: s }
                                span { "{s.verdict()}" }
                            }
                        }
                    }
                }
            }
            section { class: "block note",
                h2 { "Data" }
                p { class: "body", "{source} {n.0} trends · {n.1} catalog entries · {n.2} scenes." }
                p { class: "body dim", "{provenance}" }
            }
        }
    }
}
