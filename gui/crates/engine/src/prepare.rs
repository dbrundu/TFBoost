//! Before a run: checks the files a job needs and fills its directory. The
//! programs crash, or stop with a success status, when a file is missing or
//! has too few columns, so it pays to look first.

use std::path::Path;

use domain::Job;
use domain::analysis::{AnalysisForm, Noise};
use domain::circuit::Readout;
use domain::number::parse_int;
use domain::signal;
use domain::tools::{DIAMOND_DIR, DeconvolutionForm, DiamondForm, ResamplingForm, Tracks};

use crate::files::{Places, matching, read, text};
use crate::{EngineError, Result};

fn whole(text: &str) -> usize {
    parse_int(text)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(0)
}

/// Ties a path problem to its field.
fn at(field: &'static str) -> impl Fn(EngineError) -> EngineError {
    move |err| match err {
        EngineError::NotFound => EngineError::field(field, "This doesn't exist"),
        EngineError::Refused(message) => EngineError::field(field, message),
        other => other,
    }
}

fn folder(places: &Places, field: &'static str, path: &str) -> Result<std::path::PathBuf> {
    let dir = places.resolve(path).map_err(at(field))?;
    if dir.is_dir() {
        Ok(dir)
    } else {
        Err(EngineError::field(field, "This is a file, not a folder"))
    }
}

/// Checks that a file has numbers, and in every line as many columns as the
/// program will read.
fn check_signal(
    field: &str,
    file: &Path,
    separator: domain::analysis::Separator,
    skip: usize,
    column: usize,
) -> Result<()> {
    let contents = read(file)?;
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    if let Some(line) = signal::short_line(&contents, separator, skip, column) {
        return Err(EngineError::field(
            field,
            format!(
                "Line {line} of {name} has fewer than {} columns. Check the separator and the lines to skip",
                column + 1
            ),
        ));
    }
    if signal::read(&contents, separator, skip, column).1.len() < 2 {
        return Err(EngineError::field(
            field,
            format!("{name} has no numbers to read"),
        ));
    }
    Ok(())
}

/// Checks the job and fills `run`, which already has `etc/`, `build/`, `data/`
/// and `plots/`. Returns how many files the program will go through.
pub(crate) fn prepare(places: &Places, job: &Job, run: &Path) -> Result<Option<u64>> {
    match job {
        Job::Analysis(form) => analysis(places, form).map(Some),
        Job::Deconvolution(form) => deconvolution(places, form).map(|()| None),
        Job::Resampling(form) => resampling(places, form, run).map(Some),
        Job::Diamond(form) => diamond(places, form).map(Some),
    }
}

fn analysis(places: &Places, form: &AnalysisForm) -> Result<u64> {
    let dir = folder(places, "input_dir", &form.input_dir)?;
    let names = matching(&dir, &form.extension)?;
    let max = whole(&form.max_files);
    let (first, events) = if form.same_curve {
        let name = form.same_curve_file.trim();
        if !dir.join(name).is_file() {
            return Err(EngineError::field(
                "same_curve_file",
                "This file isn't in the input folder",
            ));
        }
        (name.to_owned(), max)
    } else {
        let Some(first) = names.first() else {
            return Err(EngineError::field(
                "extension",
                "No files in the input folder have this ending",
            ));
        };
        (first.clone(), names.len().min(max))
    };
    check_signal(
        "input_dir",
        &dir.join(first),
        form.separator,
        whole(&form.skip_lines),
        whole(&form.column),
    )?;

    if form.readout == Readout::FromFile {
        let file = places.resolve(&form.tf_file).map_err(at("tf_file"))?;
        // The program always splits this file at spaces.
        check_signal(
            "tf_file",
            &file,
            domain::analysis::Separator::Whitespace,
            whole(&form.tf_skip_lines),
            1,
        )?;
        if read(&file)?
            .lines()
            .skip(whole(&form.tf_skip_lines))
            .any(|l| l.contains('\t'))
        {
            return Err(EngineError::field(
                "tf_file",
                "The columns must be separated by spaces, not tabs",
            ));
        }
    }
    if form.noise == Noise::Files {
        let dir = folder(places, "noise_dir", &form.noise_dir)?;
        // One noise file per event; the program stops when they run out.
        let found = matching(&dir, "")?.len();
        if found < events {
            return Err(EngineError::field(
                "noise_dir",
                format!("Every event needs its own noise file: {events} events, {found} files"),
            ));
        }
    }
    Ok(events as u64)
}

fn deconvolution(places: &Places, form: &DeconvolutionForm) -> Result<()> {
    for (field, path, separator, skip) in [
        (
            "input_file",
            &form.input_file,
            form.input_separator,
            &form.input_skip,
        ),
        (
            "output_file",
            &form.output_file,
            form.output_separator,
            &form.output_skip,
        ),
    ] {
        let file = places.resolve(path).map_err(at(field))?;
        if !file.is_file() {
            return Err(EngineError::field(field, "This is a folder, not a file"));
        }
        check_signal(field, &file, separator, whole(skip), 1)?;
    }
    Ok(())
}

fn resampling(places: &Places, form: &ResamplingForm, run: &Path) -> Result<u64> {
    let source = places.resolve(&form.source).map_err(at("source"))?;
    let files = if source.is_dir() {
        matching(&source, &form.extension)?
            .into_iter()
            .map(|n| source.join(n))
            .collect()
    } else if text(&source).ends_with(form.extension.trim()) {
        vec![source]
    } else {
        Vec::new()
    };
    let Some(first) = files.first() else {
        return Err(EngineError::field("extension", "No file has this ending"));
    };
    check_signal("source", first, form.separator, whole(&form.skip_lines), 1)?;
    let staged = run.join("input");
    std::fs::create_dir(&staged)?;
    for file in &files {
        if let Some(name) = file.file_name() {
            std::os::unix::fs::symlink(file, staged.join(name))?;
        }
    }
    Ok(files.len() as u64)
}

fn diamond(places: &Places, form: &DiamondForm) -> Result<u64> {
    let dir = folder(places, "input_dir", &form.input_dir)?;
    let expected = form.expected_files();
    if let Some(missing) = expected.iter().find(|name| !dir.join(name).is_file()) {
        return Err(EngineError::field(
            "input_dir",
            format!("The file {missing} is missing from this folder"),
        ));
    }
    let skip = whole(&form.skip_lines);
    let separator = domain::analysis::Separator::Whitespace;
    if let Some(first) = expected.first() {
        check_signal(
            "input_dir",
            &dir.join(first),
            separator,
            skip,
            form.columns_needed() - 1,
        )?;
    }
    if form.tracks == Tracks::Arbitrary {
        let zin = places.resolve(&form.zin_file).map_err(at("zin_file"))?;
        check_signal("zin_file", &zin, separator, 0, 1)?;
    }
    Ok(expected.len() as u64)
}

/// After a successful run: brings the results of every program into the same
/// layout (`data/`, `plots/`) and removes what the engine added.
pub(crate) fn collect(job: &Job, run: &Path) -> std::io::Result<()> {
    let data = run.join("data");
    match job {
        Job::Analysis(_) => {}
        Job::Deconvolution(form) => {
            let name = format!("{}.txt", form.name.trim());
            std::fs::rename(run.join(&name), data.join(&name))?;
        }
        Job::Resampling(_) => {
            std::fs::rename(run.join("input/Resampled"), &data)?;
            std::fs::remove_dir_all(run.join("input"))?;
        }
        Job::Diamond(form) => {
            let out = run.join("build").join(DIAMOND_DIR);
            let currents = out.join("H3D_Currents");
            if form.tracks == Tracks::Arbitrary {
                std::fs::rename(currents.join("data_arbitrary/Currents"), &data)?;
                std::fs::rename(currents.join("data_arbitrary"), run.join("depth_steps"))?;
            } else {
                std::fs::rename(currents.join("data_NOT_arbitrary"), &data)?;
            }
            std::fs::rename(out.join("H3D_TF"), run.join("transfer_functions"))?;
        }
    }
    std::fs::remove_dir_all(run.join("build"))?;
    // Only the analysis and the deconvolution draw plots.
    let _ = std::fs::remove_dir(run.join("plots"));
    Ok(())
}
