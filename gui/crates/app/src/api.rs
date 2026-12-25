//! Server functions. Each only passes the call on to the engine.

use domain::Job;
use domain::analysis::Separator;
use domain::views::{Listing, Measurement, Preview, RunSummary, RunView, Waveform};
use leptos::prelude::*;
use leptos::server_fn::codec::Json;

use crate::error::ApiError;

/// The engine reads files and may wait for a slow disk: off the async threads.
#[cfg(feature = "ssr")]
async fn with_engine<T: Send + 'static>(
    work: impl FnOnce(engine::Engine) -> engine::Result<T> + Send + 'static,
) -> Result<T, ApiError> {
    let engine = use_context::<engine::Engine>()
        .ok_or_else(|| ApiError::internal("no engine in this context"))?;
    let result = tokio::task::spawn_blocking(move || work(engine))
        .await
        .map_err(ApiError::internal)?;
    Ok(result?)
}

#[server(endpoint = "browse", input = Json)]
pub async fn browse(path: Option<String>) -> Result<Listing, ApiError> {
    with_engine(move |engine| engine.browse(path.as_deref())).await
}

#[server(endpoint = "get_preview", input = Json)]
pub async fn get_preview(
    path: String,
    extension: String,
    separator: Separator,
    skip_lines: usize,
    column: usize,
    index: usize,
) -> Result<Preview, ApiError> {
    let options = engine::PreviewOptions {
        extension,
        separator,
        skip_lines,
        column,
        index,
    };
    with_engine(move |engine| engine.preview(&path, &options)).await
}

/// Starts the program and returns the run's id.
#[server(endpoint = "start_run", input = Json)]
pub async fn start_run(job: Job) -> Result<String, ApiError> {
    with_engine(move |engine| engine.start(job)).await
}

#[server(endpoint = "cancel_run", input = Json)]
pub async fn cancel_run(id: String) -> Result<(), ApiError> {
    with_engine(move |engine| engine.cancel(&id)).await
}

#[server(endpoint = "list_runs", input = Json)]
pub async fn list_runs() -> Result<Vec<RunSummary>, ApiError> {
    with_engine(|engine| Ok(engine.list())).await
}

#[server(endpoint = "get_run", input = Json)]
pub async fn get_run(id: String) -> Result<RunView, ApiError> {
    with_engine(move |engine| engine.view(&id)).await
}

#[server(endpoint = "get_waveform", input = Json)]
pub async fn get_waveform(id: String, index: usize) -> Result<Waveform, ApiError> {
    with_engine(move |engine| engine.waveform(&id, index)).await
}

#[server(endpoint = "get_measurements", input = Json)]
pub async fn get_measurements(id: String) -> Result<Vec<Measurement>, ApiError> {
    with_engine(move |engine| engine.measurements(&id)).await
}
