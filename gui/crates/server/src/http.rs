//! Routes: the pages, their server functions, and the files of a run.

use app::{App, shell};
use axum::Router;
use axum::extract::{FromRef, Path, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use engine::Engine;
use leptos::config::{Env, LeptosOptions};
use leptos::prelude::provide_context;
use leptos_axum::{LeptosRoutes, generate_route_list};
use tower::ServiceExt;
use tower_http::compression::CompressionLayer;
use tower_http::services::ServeFile;

use crate::guard::{self, Hosts};

#[derive(Clone, Debug)]
struct AppState {
    options: LeptosOptions,
    engine: Engine,
}

impl FromRef<AppState> for LeptosOptions {
    fn from_ref(state: &AppState) -> Self {
        state.options.clone()
    }
}

pub fn router(options: LeptosOptions, engine: Engine, hosts: Hosts) -> Router {
    let reload_port = (options.env == Env::DEV).then_some(options.reload_port);
    let provide = {
        let engine = engine.clone();
        move || provide_context(engine.clone())
    };
    let page = {
        let options = options.clone();
        move || shell(options.clone())
    };
    let state = AppState { options, engine };
    // The last layer sees a request first.
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/runs/{id}/files/{*path}", get(file))
        .leptos_routes_with_context(&state, generate_route_list(App), provide.clone(), page)
        .fallback(leptos_axum::file_and_error_handler_with_context::<
            AppState,
            _,
        >(provide, shell))
        .layer(CompressionLayer::new())
        .layer(from_fn_with_state(hosts, guard::enforce))
        .layer(from_fn_with_state(reload_port, guard::headers))
        .with_state(state)
}

/// A file of a run. PDFs open in the browser, everything else is text.
async fn file(
    State(state): State<AppState>,
    Path((id, path)): Path<(String, String)>,
    request: Request,
) -> Response {
    let Ok(file) = state.engine.file(&id, &path) else {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    };
    let pdf = file.extension().is_some_and(|e| e == "pdf");
    match ServeFile::new(file).oneshot(request).await {
        Ok(mut response) => {
            let kind = if pdf {
                "application/pdf"
            } else {
                "text/plain; charset=utf-8"
            };
            response
                .headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
            response.into_response()
        }
        Err(never) => match never {},
    }
}
