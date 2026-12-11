use crate::components::*;
use crate::store::use_engine;
use crate::Route;
use dioxus::prelude::*;
use undercurrent_core::{CatalogKind, CatalogQuery, Domain};

#[component]
pub fn Catalog() -> Element {
    let e = use_engine();
    let mut kind = use_signal(|| None::<CatalogKind>);
    let mut domain = use_signal(|| None::<Domain>);
    let mut q = use_signal(String::new);
    let items = e.catalog(&CatalogQuery { domain: domain(), kind: kind(), trend: None, q: Some(q()) });
    let count = items.len();
    rsx! {
        section { class: "page",
            PageHead {
                kicker: "ARCHIVE",
                title: "Catalog",
                sub: "Garments, labels, records, artists, films, reading, objects and places — the reference library behind every signal.",
            }
            div { class: "controls",
                input {
                    class: "search",
                    placeholder: "Search title, artist, designer, note…",
                    value: "{q}",
                    oninput: move |ev| q.set(ev.value()),
                }
                div { class: "chips",
                    button { class: if kind().is_none() { "chip on" } else { "chip" }, onclick: move |_| kind.set(None), "Everything" }
                    for k in CatalogKind::ALL {
                        button {
                            key: "{k.slug()}",
                            class: if kind() == Some(k) { "chip on" } else { "chip" },
                            onclick: move |_| kind.set(Some(k)),
                            "{k.label()}"
                        }
                    }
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
            }
            p { class: "count", "{count} entries" }
            div { class: "cat-grid",
                for c in items {
                    div { key: "{c.item.id}", class: "cat",
                        div { class: "cat-head",
                            span { class: "cat-kind", "{c.item.kind.label()}" }
                            StageBadge { stage: c.stage }
                        }
                        h4 { "{c.item.title}" }
                        if c.item.creator.is_some() || c.item.year.is_some() {
                            span { class: "cat-by",
                                {c.item.creator.clone().unwrap_or_default()}
                                if let Some(y) = c.item.year { " · {y}" }
                            }
                        }
                        p { "{c.item.note}" }
                        div { class: "cat-foot",
                            Link { to: Route::TrendPage { id: c.item.trend_id.clone() },
                                DomainTag { domain: c.domain }
                                " {c.trend_name} →"
                            }
                            if let Some(p) = c.item.price {
                                span { class: "price", "{p.label()}" }
                            }
                        }
                    }
                }
            }
        }
    }
}
