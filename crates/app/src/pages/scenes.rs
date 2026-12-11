use crate::components::*;
use crate::store::use_engine;
use dioxus::prelude::*;

#[component]
pub fn Scenes() -> Element {
    let e = use_engine();
    let scenes = e.scenes();
    rsx! {
        section { class: "page",
            PageHead {
                kicker: "CONSTELLATIONS",
                title: "Scenes",
                sub: "Trends don't travel alone. A scene is the sound, the clothes, the images and the rituals that move together — read them as a whole.",
            }
            div { class: "scenes",
                for s in scenes {
                    article { key: "{s.scene.id}", class: "scene",
                        div { class: "scene-band", style: "background: linear-gradient(120deg, {s.scene.palette.join(\", \")})" }
                        div { class: "scene-body",
                            div { class: "scene-top",
                                h2 { "{s.scene.name}" }
                                div { class: "scene-ug",
                                    label { "UG avg" }
                                    strong { "{s.underground:.0}" }
                                }
                            }
                            p { class: "manifesto", "“{s.scene.manifesto}”" }
                            div { class: "scene-meta",
                                span { "⌖ {s.scene.cities.join(\" · \")}" }
                                span {
                                    for d in s.domains.iter().copied() {
                                        DomainTag { key: "{d.slug()}", domain: d }
                                    }
                                }
                            }
                            div { class: "minis",
                                for t in s.trends {
                                    MiniChip { key: "{t.id}", t }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
