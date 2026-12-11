use crate::components::*;
use crate::store::use_engine;
use dioxus::prelude::*;
use undercurrent_core::{Domain, SortKey, Stage, TrendQuery};

const SORTS: [(SortKey, &str); 4] = [
    (SortKey::Underground, "Underground"),
    (SortKey::Velocity, "Momentum"),
    (SortKey::Heat, "Heat"),
    (SortKey::Saturation, "Most saturated"),
];

#[component]
pub fn Trends() -> Element {
    let e = use_engine();
    let mut domain = use_signal(|| None::<Domain>);
    let mut stage = use_signal(|| None::<Stage>);
    let mut sort = use_signal(SortKey::default);
    let mut q = use_signal(String::new);
    let list = e.trends(&TrendQuery {
        domain: domain(),
        stage: stage(),
        sort: sort(),
        q: Some(q()),
        limit: None,
    });
    let count = list.len();
    rsx! {
        section { class: "page",
            PageHead {
                kicker: "INDEX",
                title: "All signals",
                sub: "Filter by field and lifecycle stage. Default sort: Underground Index — strong in the niche, weak in the mainstream.",
            }
            div { class: "controls",
                input {
                    class: "search",
                    placeholder: "Search genre, city, reference, tag…",
                    value: "{q}",
                    oninput: move |ev| q.set(ev.value()),
                }
                div { class: "chips",
                    button { class: if domain().is_none() { "chip on" } else { "chip" }, onclick: move |_| domain.set(None), "All fields" }
                    for d in Domain::ALL {
                        button {
                            key: "{d.slug()}",
                            class: if domain() == Some(d) { "chip on" } else { "chip" },
                            onclick: move |_| domain.set(Some(d)),
                            "{d.label()}"
                        }
                    }
                }
                div { class: "chips",
                    button { class: if stage().is_none() { "chip on" } else { "chip" }, onclick: move |_| stage.set(None), "All stages" }
                    for s in Stage::ALL {
                        button {
                            key: "{s.slug()}",
                            class: if stage() == Some(s) { "chip on stage-{s.slug()}" } else { "chip" },
                            onclick: move |_| stage.set(Some(s)),
                            "{s.label()}"
                        }
                    }
                }
                div { class: "chips sort",
                    span { class: "kicker", "SORT" }
                    for (k, label) in SORTS {
                        button {
                            key: "{label}",
                            class: if sort() == k { "chip on" } else { "chip" },
                            onclick: move |_| sort.set(k),
                            "{label}"
                        }
                    }
                }
            }
            p { class: "count", "{count} signals" }
            div { class: "grid",
                for t in list {
                    TrendCard { key: "{t.id}", t }
                }
            }
        }
    }
}
