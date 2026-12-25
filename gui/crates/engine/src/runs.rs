//! Starting, following and listing runs.

use std::collections::VecDeque;
use std::io::{BufWriter, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use domain::Job;
use domain::progress::{LogScan, strip_ansi};
use domain::views::{Listing, Preview, RunRecord, RunStatus, RunSummary, RunView};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Notify;

use crate::files::{Places, PreviewOptions, matching, text};
use crate::prepare::{collect, prepare};
use crate::{Config, EngineError, Result};

/// Lines of output shown in the page.
const TAIL: usize = 200;
/// A run that warns about every sample would fill the disk.
const MAX_LOG: u64 = 32 * 1024 * 1024;

/// The one entry point of this crate. Cheap to clone.
#[derive(Clone, Debug)]
pub struct Engine {
    config: Arc<Config>,
    pub(crate) places: Places,
    results: Arc<PathBuf>,
    active: Arc<Mutex<Option<Active>>>,
}

/// The run in progress. One at a time: each program uses every core.
#[derive(Clone, Debug)]
struct Active {
    id: String,
    cancel: Arc<Notify>,
    live: Arc<Mutex<Live>>,
}

#[derive(Debug)]
struct Live {
    record: RunRecord,
    tail: VecDeque<String>,
    log: BufWriter<std::fs::File>,
    logged: u64,
    /// The message of a C++ exception, from the line `what():  …`.
    exception: Option<String>,
}

/// The data is plain values, usable even if another thread panicked.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Live {
    fn line(&mut self, raw: &[u8]) {
        let line = strip_ansi(String::from_utf8_lossy(raw).trim_end());
        self.record.scan.line(&line);
        if let Some((_, what)) = line.split_once("what():") {
            self.exception = Some(what.trim().to_owned());
        }
        if self.logged < MAX_LOG {
            self.logged += line.len() as u64 + 1;
            // The log is a convenience: a full disk must not stop the run.
            let _ = writeln!(self.log, "{line}");
            if self.logged >= MAX_LOG {
                let _ = writeln!(self.log, "[The rest of the output was left out.]");
            }
        }
        if self.tail.len() == TAIL {
            self.tail.pop_front();
        }
        self.tail.push_back(line);
    }
}

fn now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

/// Reads one of the program's outputs to its end.
async fn pump(stream: impl AsyncRead + Unpin, live: Arc<Mutex<Live>>) {
    let mut reader = BufReader::new(stream);
    let mut line = Vec::new();
    while reader
        .read_until(b'\n', &mut line)
        .await
        .is_ok_and(|n| n > 0)
    {
        lock(&live).line(&line);
        line.clear();
    }
}

impl Engine {
    pub fn new(config: Config) -> Result<Self> {
        let results = config.data_dir.join("results");
        std::fs::create_dir_all(&results)?;
        let mut places = vec![("Data", config.data_dir.as_path())];
        if let Some(examples) = &config.examples_dir {
            places.push(("Examples", examples));
        }
        let engine = Self {
            places: Places::new(&places),
            results: Arc::new(results.canonicalize()?),
            active: Arc::default(),
            config: Arc::new(config),
        };
        engine.mark_interrupted();
        Ok(engine)
    }

    /// Runs still marked as running belong to a server that is gone.
    fn mark_interrupted(&self) {
        for mut record in self.records() {
            if record.status == RunStatus::Running {
                record.status = RunStatus::Interrupted;
                if let Err(err) = save(&self.results.join(&record.id), &record) {
                    tracing::warn!(run = record.id, error = %err, "cannot update an interrupted run");
                }
            }
        }
    }

    pub fn browse(&self, path: Option<&str>) -> Result<Listing> {
        self.places.browse(path)
    }

    pub fn preview(&self, path: &str, options: &PreviewOptions) -> Result<Preview> {
        self.places.preview(path, options)
    }

    fn program(&self, job: &Job) -> Result<PathBuf> {
        let name = format!("{}_{}", job.program(), self.config.backend);
        self.config
            .bin_dir
            .join(&name)
            .canonicalize()
            .ok()
            .filter(|p| p.is_file())
            .ok_or_else(|| {
                EngineError::Refused(format!(
                    "The program {name} isn't in {}.",
                    self.config.bin_dir.display()
                ))
            })
    }

    /// Creates `<results>/<time>-<job>`.
    fn create_dir(&self, job: &Job) -> Result<(String, PathBuf)> {
        let base = format!(
            "{}-{}",
            jiff::Timestamp::now().strftime("%Y%m%d-%H%M%S"),
            job.slug()
        );
        for n in 1..100 {
            let id = if n == 1 {
                base.clone()
            } else {
                format!("{base}-{n}")
            };
            let dir = self.results.join(&id);
            match std::fs::create_dir(&dir) {
                Ok(()) => return Ok((id, dir)),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(err) => return Err(err.into()),
            }
        }
        Err(EngineError::Refused(
            "Too many runs in the same second.".to_owned(),
        ))
    }

    /// Writes the configuration, starts the program and returns the run's id.
    pub fn start(&self, job: Job) -> Result<String> {
        let mut active = lock(&self.active);
        if active.is_some() {
            return Err(EngineError::Refused(
                "Another run is in progress. Wait for it, or cancel it.".to_owned(),
            ));
        }
        let config = job.config().map_err(EngineError::Invalid)?;
        let program = self.program(&job)?;
        let (id, dir) = self.create_dir(&job)?;
        let started = self.launch(&id, &dir, job, &config, &program);
        match started {
            Ok((child, run)) => {
                *active = Some(run.clone());
                drop(active);
                tracing::info!(run = id, program = %program.display(), "started");
                tokio::spawn(self.clone().follow(child, run, dir));
                Ok(id)
            }
            Err(err) => {
                // Nothing ran: leave no trace of the attempt.
                let _ = std::fs::remove_dir_all(&dir);
                Err(err)
            }
        }
    }

    fn launch(
        &self,
        id: &str,
        dir: &Path,
        job: Job,
        config: &str,
        program: &Path,
    ) -> Result<(Child, Active)> {
        for sub in ["etc", "build", "data", "plots"] {
            std::fs::create_dir(dir.join(sub))?;
        }
        std::fs::write(dir.join("etc").join(job.config_name()), config)?;
        let total = prepare(&self.places, &job, dir)?;
        let record = RunRecord {
            id: id.to_owned(),
            job,
            status: RunStatus::Running,
            started_ms: now_ms(),
            finished_ms: None,
            total,
            scan: LogScan::default(),
            message: None,
        };
        save(dir, &record)?;
        let live = Live {
            record,
            tail: VecDeque::with_capacity(TAIL),
            log: BufWriter::new(std::fs::File::create(dir.join("log.txt"))?),
            logged: 0,
            exception: None,
        };
        // Started directly, not through a shell: nothing in a path or a name
        // is ever interpreted.
        let child = Command::new(program)
            .current_dir(dir.join("build"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        let run = Active {
            id: id.to_owned(),
            cancel: Arc::default(),
            live: Arc::new(Mutex::new(live)),
        };
        Ok((child, run))
    }

    /// Waits for the program, then sorts out its results.
    async fn follow(self, mut child: Child, run: Active, dir: PathBuf) {
        let stdout = child
            .stdout
            .take()
            .map(|s| tokio::spawn(pump(s, run.live.clone())));
        let stderr = child
            .stderr
            .take()
            .map(|s| tokio::spawn(pump(s, run.live.clone())));
        let (exit, cancelled) = tokio::select! {
            exit = child.wait() => (exit, false),
            () = run.cancel.notified() => {
                let _ = child.start_kill();
                (child.wait().await, true)
            }
        };
        for task in [stdout, stderr].into_iter().flatten() {
            let _ = task.await;
        }

        let record = {
            let mut live = lock(&run.live);
            let _ = live.log.flush();
            let (mut status, mut message) = if cancelled {
                (RunStatus::Cancelled, None)
            } else {
                outcome(exit, &live.record.scan, live.exception.as_deref())
            };
            if status == RunStatus::Completed
                && let Err(err) = collect(&live.record.job, &dir)
            {
                tracing::error!(run = run.id, error = %err, "cannot collect the results");
                status = RunStatus::Failed;
                message = Some(
                    "The program ended, but its results are not where they should be.".to_owned(),
                );
            }
            live.record.status = status;
            live.record.message = message;
            live.record.finished_ms = Some(now_ms());
            live.record.clone()
        };
        tracing::info!(run = run.id, status = record.status.label(), "finished");
        if let Err(err) = save(&dir, &record) {
            tracing::error!(run = run.id, error = %err, "cannot save the run");
        }
        *lock(&self.active) = None;
    }

    pub fn cancel(&self, id: &str) -> Result<()> {
        match lock(&self.active).as_ref() {
            // `notify_one` keeps the signal if nobody waits yet.
            Some(run) if run.id == id => {
                run.cancel.notify_one();
                Ok(())
            }
            _ => Err(EngineError::Refused(
                "This run has already ended.".to_owned(),
            )),
        }
    }

    /// The live state of the run in progress, if it is `id`.
    fn live(&self, id: &str) -> Option<(RunRecord, Vec<String>)> {
        let active = lock(&self.active);
        let run = active.as_ref().filter(|run| run.id == id)?;
        let live = lock(&run.live);
        Some((live.record.clone(), live.tail.iter().cloned().collect()))
    }

    /// The directory of run `id`. The id comes from the browser: it must name
    /// a direct child of the results folder.
    pub(crate) fn run_dir(&self, id: &str) -> Result<PathBuf> {
        let safe = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        let dir = self.results.join(id);
        if safe && dir.join("run.json").is_file() {
            Ok(dir)
        } else {
            Err(EngineError::NotFound)
        }
    }

    pub fn record(&self, id: &str) -> Result<RunRecord> {
        let dir = self.run_dir(id)?;
        if let Some((record, _)) = self.live(id) {
            return Ok(record);
        }
        load(&dir).ok_or(EngineError::NotFound)
    }

    pub fn view(&self, id: &str) -> Result<RunView> {
        let dir = self.run_dir(id)?;
        let (record, log) = match self.live(id) {
            Some(live) => live,
            None => {
                let log = std::fs::read(dir.join("log.txt")).unwrap_or_default();
                let log = String::from_utf8_lossy(&log);
                let lines: Vec<&str> = log.lines().collect();
                let tail = lines[lines.len().saturating_sub(TAIL)..]
                    .iter()
                    .map(|l| (*l).to_owned())
                    .collect();
                (load(&dir).ok_or(EngineError::NotFound)?, tail)
            }
        };
        let config = format!("etc/{}", record.job.config_name());
        let mut files = vec![config.clone(), "log.txt".to_owned()];
        if dir.join("LOG.log").is_file() {
            files.push("LOG.log".to_owned());
        }
        files.extend(
            matching(&dir.join("plots"), ".pdf")
                .unwrap_or_default()
                .into_iter()
                .map(|n| format!("plots/{n}")),
        );
        Ok(RunView {
            log,
            files,
            signals: matching(&dir.join("data"), "").map_or(0, |n| n.len()),
            folder: self.shown_path(&dir),
            config: std::fs::read_to_string(dir.join(config)).unwrap_or_default(),
            record,
        })
    }

    /// The path as the user knows it: outside the container, if there is one.
    fn shown_path(&self, dir: &Path) -> String {
        match (
            &self.config.host_data_dir,
            dir.strip_prefix(self.results.as_path()),
        ) {
            (Some(host), Ok(rest)) => {
                format!("{}/results/{}", host.trim_end_matches('/'), rest.display())
            }
            _ => text(dir),
        }
    }

    fn records(&self) -> Vec<RunRecord> {
        let Ok(entries) = std::fs::read_dir(self.results.as_path()) else {
            return Vec::new();
        };
        let mut records: Vec<RunRecord> =
            entries.flatten().filter_map(|e| load(&e.path())).collect();
        records.sort_by(|a, b| {
            b.started_ms
                .cmp(&a.started_ms)
                .then_with(|| b.id.cmp(&a.id))
        });
        records
    }

    /// Every run, newest first.
    pub fn list(&self) -> Vec<RunSummary> {
        self.records()
            .into_iter()
            .map(|saved| self.live(&saved.id).map_or(saved, |(live, _)| live))
            .map(|r| RunSummary {
                title: r.job.title().to_owned(),
                subject: r.job.subject().to_owned(),
                status: r.status,
                started_ms: r.started_ms,
                finished_ms: r.finished_ms,
                started: r.scan.started,
                id: r.id,
            })
            .collect()
    }

    /// A file inside a run's folder, for download.
    pub fn file(&self, id: &str, path: &str) -> Result<PathBuf> {
        let dir = self.run_dir(id)?;
        let file = dir
            .join(path)
            .canonicalize()
            .map_err(|_| EngineError::NotFound)?;
        if file.starts_with(&dir) && file.is_file() {
            Ok(file)
        } else {
            Err(EngineError::NotFound)
        }
    }
}

/// How a program that wasn't cancelled ended.
fn outcome(
    exit: std::io::Result<ExitStatus>,
    scan: &LogScan,
    exception: Option<&str>,
) -> (RunStatus, Option<String>) {
    if let Some(message) = &scan.fatal {
        return (RunStatus::Failed, Some(message.clone()));
    }
    let message = match exit {
        Ok(status) if status.success() => return (RunStatus::Completed, None),
        Ok(status) => match (exception, status.signal(), status.code()) {
            (Some(what), ..) => format!("The program stopped with an error: {what}"),
            (None, Some(signal), _) => {
                format!("The program crashed (signal {signal}). The log may show where.")
            }
            (None, None, code) => {
                format!("The program stopped with status {}.", code.unwrap_or(-1))
            }
        },
        Err(err) => format!("The program could not be followed: {err}"),
    };
    (RunStatus::Failed, Some(message))
}

fn load(dir: &Path) -> Option<RunRecord> {
    serde_json::from_slice(&std::fs::read(dir.join("run.json")).ok()?).ok()
}

/// Writes `run.json` in one step, so a reader never sees half of it.
fn save(dir: &Path, record: &RunRecord) -> std::io::Result<()> {
    let part = dir.join("run.json.part");
    std::fs::write(&part, serde_json::to_vec_pretty(record)?)?;
    std::fs::rename(part, dir.join("run.json"))
}
