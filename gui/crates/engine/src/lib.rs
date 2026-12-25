//! Runs the TFBoost programs and reads their files.
//!
//! Every run gets its own directory under `<data>/results`. The programs read
//! `../etc/<name>.cfg` relative to where they start, so starting them in the
//! run's own `build/` gives each run a private configuration, without touching
//! the C++ code (docs/gui/ARCHITECTURE.md).

mod files;
mod prepare;
mod results;
mod runs;

use std::path::PathBuf;

use domain::FieldError;

pub use files::PreviewOptions;
pub use runs::Engine;

/// Where things are.
#[derive(Clone, Debug)]
pub struct Config {
    /// Input signals are read from here; results go to `results/` below it.
    pub data_dir: PathBuf,
    /// The example signals of the repository, read-only.
    pub examples_dir: Option<PathBuf>,
    /// The compiled programs.
    pub bin_dir: PathBuf,
    /// The suffix of the programs to use: `tbb`, `omp`, `cpp` or `cuda`.
    pub backend: String,
    /// `data_dir` as the user knows it, when the GUI runs in a container.
    pub host_data_dir: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// The form has problems; each names its field.
    #[error("Some settings need attention.")]
    Invalid(Vec<FieldError>),
    #[error("{0}")]
    Refused(String),
    #[error("Not found.")]
    NotFound,
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl EngineError {
    fn field(field: &str, message: impl Into<String>) -> Self {
        Self::Invalid(vec![FieldError {
            field: field.to_owned(),
            message: message.into(),
        }])
    }
}

pub type Result<T, E = EngineError> = std::result::Result<T, E>;
