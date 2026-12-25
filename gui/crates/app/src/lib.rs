//! The TFBoost GUI: pages, components and server functions.
//!
//! Built twice: with `ssr` for the server and with `hydrate` for the WASM
//! bundle. Never enable both.

pub mod api;
mod chart;
mod error;
mod fields;
mod forms;
mod pages;
mod preview;
mod run_panel;
#[cfg(feature = "ssr")]
pub mod security;

use leptos::prelude::*;
use leptos_meta::{Link, MetaTags, Stylesheet, Title, provide_meta_context};
use leptos_router::components::{A, Route, Router, Routes};
use leptos_router::{SsrMode, path};

pub use error::ApiError;

use crate::forms::Forms;
use crate::pages::analysis::AnalysisPage;
use crate::pages::deconvolution::DeconvolutionPage;
use crate::pages::diamond::DiamondPage;
use crate::pages::resampling::ResamplingPage;
use crate::pages::run::RunPage;
use crate::pages::runs::RunsPage;

/// The HTML document around the app, rendered on the server only.
pub fn shell(options: LeptosOptions) -> impl IntoView {
    #[cfg(feature = "ssr")]
    security::set_page_policy(&options);

    view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8" />
                <meta name="viewport" content="width=device-width, initial-scale=1" />
                <meta name="color-scheme" content="light dark" />
                <AutoReload options=options.clone() />
                <HydrationScripts options />
                <MetaTags />
            </head>
            <body>
                <App />
            </body>
        </html>
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();
    Forms::provide();
    view! {
        <Stylesheet id="leptos" href="/pkg/tfboost-gui.css" />
        <Link rel="icon" href="/favicon.svg" type_="image/svg+xml" />
        <Title formatter=|page: String| format!("{page} · TFBoost") />
        <Router>
            <header class="top">
                <A href="/" attr:class="brand">
                    <img src="/favicon.svg" alt="" width="22" height="22" />
                    "TFBoost"
                </A>
                <nav aria-label="Main">
                    <A href="/" exact=true>"Analysis"</A>
                    <A href="/deconvolution">"Deconvolution"</A>
                    <A href="/resampling">"Resampling"</A>
                    <A href="/diamond">"3D diamond"</A>
                    <A href="/runs">"Runs"</A>
                </nav>
            </header>
            <main>
                <Routes fallback=NotFound>
                    <Route path=path!("/") view=AnalysisPage />
                    <Route path=path!("/deconvolution") view=DeconvolutionPage />
                    <Route path=path!("/resampling") view=ResamplingPage />
                    <Route path=path!("/diamond") view=DiamondPage />
                    // Async: the list is in the page before it is shown.
                    <Route path=path!("/runs") view=RunsPage ssr=SsrMode::Async />
                    <Route path=path!("/runs/:id") view=RunPage ssr=SsrMode::Async />
                </Routes>
            </main>
        </Router>
    }
}

#[component]
fn NotFound() -> impl IntoView {
    #[cfg(feature = "ssr")]
    if let Some(response) = use_context::<leptos_axum::ResponseOptions>() {
        response.set_status(http::StatusCode::NOT_FOUND);
    }
    view! {
        <Title text="Not found" />
        <h1>"Page not found"</h1>
        <p><A href="/">"Go to the analysis"</A></p>
    }
}
