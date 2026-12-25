//! What the server sends to the page.

use serde::{Deserialize, Serialize};

use crate::histogram::Histogram;
use crate::job::Job;
use crate::progress::LogScan;
use crate::signal::{Points, SignalInfo};

/// A folder the user may start browsing from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub label: String,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listing {
    pub path: String,
    /// `None` at the top of a place.
    pub parent: Option<String>,
    pub folders: Vec<String>,
    /// The first files by name; `file_count` counts them all.
    pub files: Vec<String>,
    pub file_count: usize,
    /// The most frequent file ending here, such as `.txt`.
    pub common_extension: Option<String>,
    pub places: Vec<Place>,
}

/// One signal file, for a look before running.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preview {
    pub file: String,
    pub index: usize,
    /// Matching files in the folder, or 1 for a single file.
    pub count: usize,
    pub info: SignalInfo,
    pub points: Points,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Running,
    Completed,
    Failed,
    Cancelled,
    /// The server stopped while the program was running.
    Interrupted,
}

impl RunStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::Completed => "Completed",
            Self::Failed => "Failed",
            Self::Cancelled => "Cancelled",
            Self::Interrupted => "Interrupted",
        }
    }
}

/// A run as saved in its `run.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunRecord {
    pub id: String,
    pub job: Job,
    pub status: RunStatus,
    /// Milliseconds since 1970.
    pub started_ms: i64,
    pub finished_ms: Option<i64>,
    /// Files to process, when known in advance.
    pub total: Option<u64>,
    pub scan: LogScan,
    /// Why it failed.
    pub message: Option<String>,
}

/// A run in the list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunSummary {
    pub id: String,
    pub title: String,
    pub subject: String,
    pub status: RunStatus,
    pub started_ms: i64,
    pub finished_ms: Option<i64>,
    pub started: u64,
}

/// A run in full.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunView {
    pub record: RunRecord,
    /// The last lines of the program's output.
    pub log: Vec<String>,
    /// Files to download, relative to the run's folder.
    pub files: Vec<String>,
    /// Signals in `data/`.
    pub signals: usize,
    /// The run's folder, as the user sees it on their machine.
    pub folder: String,
    pub config: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Series {
    pub name: String,
    pub points: Points,
}

/// One plot of signals over time (in seconds).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Panel {
    pub title: String,
    pub y_name: String,
    pub y_unit: String,
    pub series: Vec<Series>,
}

/// One processed signal with what it came from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waveform {
    pub file: String,
    pub index: usize,
    pub count: usize,
    pub panels: Vec<Panel>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistogramGroup {
    Clean,
    Noisy,
    Jitter,
}

/// A measured quantity over all events.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Measurement {
    pub group: HistogramGroup,
    pub title: String,
    /// The ROOT macro, relative to the run's folder.
    pub file: String,
    /// From the bins, so to within the bin width.
    pub mean: f64,
    pub sigma: f64,
    pub histogram: Histogram,
}
