use crate::components::*;
use crate::store::use_engine;
use crate::Route;
use dioxus::prelude::*;

#[component]
pub fn SoldOut() -> Element {
    let e = use_engine();
    let list = e.sold_out();
    rsx! {
        section { class: "page",
            PageHead {
                kicker: "GRAVEYARD",
                title: "Sold out",
                sub: "Absorbed by the algorithm or abandoned by the core. Respect the roots, stop wearing the uniform — and take the exit route.",
            }
            div { class: "graves",
                for s in list {
                    article { key: "{s.trend.id}", class: "grave",
                        div { class: "grave-main",
                            div { class: "card-top",
                                DomainTag { domain: s.trend.domain }
                                StageBadge { stage: s.trend.stage }
                            }
                            Link { to: Route::TrendPage { id: s.trend.id.clone() },
                                h3 { class: "struck", "{s.trend.name}" }
                            }
                            p { class: "tagline", "{s.trend.tagline}" }
                            div { class: "sat-row",
                                label { "SATURATION" }
                                Meter { value: s.trend.metrics.saturation * 100.0, tone: "alert" }
                                strong { "{s.trend.metrics.saturation * 100.0:.0}%" }
                            }
                        }
                        div { class: "exit",
                            span { class: "kicker", "EXIT ROUTE →" }
                            if s.next_wave.is_empty() {
                                p { class: "hint", "No open successor yet. Go dig." }
                            }
                            div { class: "minis",
                                for n in s.next_wave {
                                    MiniChip { key: "{n.id}", t: n }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
