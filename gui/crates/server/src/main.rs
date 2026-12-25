//! `tfboost-gui`: serves the GUI and runs the TFBoost programs.

mod guard;
mod healthcheck;
mod http;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use engine::{Config, Engine};
use leptos::config::get_configuration;
use tracing_subscriber::EnvFilter;

use crate::guard::Hosts;

/// The GUI of TFBoost, used in a browser.
#[derive(Debug, Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Folder with the input signals; results go to `results/` in it
    #[arg(long, env = "TFBOOST_DATA_DIR", default_value = "../data")]
    data_dir: PathBuf,

    /// Folder with TFBoost's example signals
    #[arg(long, env = "TFBOOST_EXAMPLES_DIR", default_value = "../examples")]
    examples_dir: PathBuf,

    /// Folder with the compiled TFBoost programs
    #[arg(long, env = "TFBOOST_BIN_DIR", default_value = "../build")]
    bin_dir: PathBuf,

    /// Which programs to run: tbb, omp, cpp or cuda
    #[arg(long, env = "TFBOOST_BACKEND", default_value = "tbb", value_parser = ["tbb", "omp", "cpp", "cuda"])]
    backend: String,

    /// The data folder as the user knows it, when this runs in a container
    #[arg(long, env = "TFBOOST_HOST_DATA_DIR")]
    host_data_dir: Option<String>,

    /// Further names this server may be reached under, separated by commas
    #[arg(long, env = "TFBOOST_ALLOWED_HOSTS", value_delimiter = ',')]
    allowed_hosts: Vec<String>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Exit with 0 if the server on this machine answers
    Healthcheck,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    if matches!(cli.command, Some(Command::Healthcheck)) {
        return if healthcheck::check().await {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    match serve(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!(error = %err, "cannot serve the GUI");
            ExitCode::FAILURE
        }
    }
}

async fn serve(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    let options = get_configuration(None)?.leptos_options;
    let address = options.site_addr;
    if !cli.bin_dir.is_dir() {
        tracing::warn!(folder = %cli.bin_dir.display(), "no TFBoost programs here; build them, or set TFBOOST_BIN_DIR");
    }
    let engine = Engine::new(Config {
        data_dir: cli.data_dir,
        examples_dir: Some(cli.examples_dir),
        bin_dir: cli.bin_dir,
        backend: cli.backend,
        host_data_dir: cli.host_data_dir.filter(|d| !d.is_empty()),
    })?;
    let router = http::router(options, engine, Hosts::new(&cli.allowed_hosts));
    let listener = tokio::net::TcpListener::bind(address).await?;
    tracing::info!(%address, "listening");
    // A stop does not wait for open pages, and ends a program that still
    // runs: its process is killed with the task that follows it.
    tokio::select! {
        result = axum::serve(listener, router) => result?,
        () = stop() => tracing::info!("stopping"),
    }
    Ok(())
}

/// Ctrl+C, or SIGTERM from `podman stop` and systemd.
async fn stop() {
    use tokio::signal::unix::{SignalKind, signal};
    let terminate = async {
        match signal(SignalKind::terminate()) {
            Ok(mut signal) => drop(signal.recv().await),
            Err(_) => std::future::pending().await,
        }
    };
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        () = terminate => {}
    }
}
