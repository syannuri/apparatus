//! UNDERCURRENT — one Rust codebase for Web, Android, iOS and desktop.

mod components;
mod pages;
mod store;

use dioxus::prelude::*;
use pages::*;

const MAIN_CSS: Asset = asset!("/assets/main.css");
const FAVICON: Asset = asset!("/assets/favicon.svg");

#[derive(Routable, Clone, PartialEq, Debug)]
#[rustfmt::skip]
pub enum Route {
    #[layout(Shell)]
        #[route("/")]
        Radar {},
        #[route("/trends")]
        Trends {},
        #[route("/trend/:id")]
        TrendPage { id: String },
        #[route("/scenes")]
        Scenes {},
        #[route("/catalog")]
        Catalog {},
        #[route("/sold-out")]
        SoldOut {},
        #[route("/manifesto")]
        Manifesto {},
        #[route("/:..segments")]
        NotFound { segments: Vec<String> },
}

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    store::provide_store();
    rsx! {
        document::Link { rel: "icon", href: FAVICON }
        document::Link { rel: "preconnect", href: "https://fonts.googleapis.com" }
        document::Link {
            rel: "stylesheet",
            href: "https://fonts.googleapis.com/css2?family=Instrument+Serif:ital@0;1&family=Inter+Tight:wght@400;500;600&family=JetBrains+Mono:wght@400;600&display=swap",
        }
        document::Link { rel: "stylesheet", href: MAIN_CSS }
        document::Meta { name: "viewport", content: "width=device-width, initial-scale=1, viewport-fit=cover" }
        document::Meta { name: "theme-color", content: "#0c0c0b" }
        Router::<Route> {}
    }
}
