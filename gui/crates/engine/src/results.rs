//! Reading what a run produced, ready to plot.

use std::path::Path;

use domain::Job;
use domain::analysis::{MEASURES, Separator};
use domain::circuit::Readout;
use domain::histogram::Histogram;
use domain::number::{parse_float, parse_int};
use domain::signal::{self, Points};
use domain::tools::Tracks;
use domain::views::{HistogramGroup, Measurement, Panel, Series, Waveform};

use crate::files::{MAX_POINTS, matching, read};
use crate::{Engine, EngineError, Result};

/// Bars per histogram in the page.
const MAX_BARS: usize = 60;

fn curve(file: &Path, separator: Separator, skip: usize, column: usize) -> Points {
    read(file)
        .map(|t| signal::read(&t, separator, skip, column).1)
        .unwrap_or_default()
}

fn panel(title: &str, y: (&str, &str), series: Vec<(&str, Points)>) -> Panel {
    Panel {
        title: title.to_owned(),
        y_name: y.0.to_owned(),
        y_unit: y.1.to_owned(),
        series: series
            .into_iter()
            .filter(|(_, points)| !points.is_empty())
            .map(|(name, points)| Series {
                name: name.to_owned(),
                points: signal::thin(&points, MAX_POINTS),
            })
            .collect(),
    }
}

impl Engine {
    /// The `index`-th signal a run produced, with the signal it came from.
    /// Input files that have gone since are left out.
    pub fn waveform(&self, id: &str, index: usize) -> Result<Waveform> {
        let job = self.record(id)?.job;
        let data = self.run_dir(id)?.join("data");
        let names = matching(&data, "")?;
        let last = names.len().checked_sub(1).ok_or(EngineError::NotFound)?;
        let index = index.min(last);
        let name = &names[index];
        let output = curve(&data.join(name), Separator::Whitespace, 0, 1);
        let int = |t: &str| {
            parse_int(t)
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or(0)
        };
        let input = |path: &str, separator, skip: &str, column| {
            self.places
                .resolve(path)
                .map(|f| curve(&f, separator, int(skip), column))
                .unwrap_or_default()
        };
        let current = ("Current", "A");
        let voltage = ("Voltage", "V");

        let panels = match &job {
            Job::Analysis(form) => {
                let file = format!("{}/{name}", form.input_dir.trim());
                let raw = input(&file, form.separator, &form.skip_lines, int(&form.column));
                // As the program sees it: its own time step, offset and scale.
                let dt = parse_float(&form.dt).unwrap_or(1.0);
                let scale = parse_float(&form.scale).unwrap_or(1.0);
                let offset = int(&form.offset);
                let seen = raw
                    .iter()
                    .enumerate()
                    .map(|(i, p)| ((i + offset) as f64 * dt, p.1 * scale))
                    .collect();
                let y = if form.readout == Readout::None {
                    voltage
                } else {
                    current
                };
                vec![
                    panel("Input signal", y, vec![("Input", seen)]),
                    panel("Output signal", voltage, vec![("Output", output)]),
                ]
            }
            Job::Deconvolution(form) => vec![
                panel(
                    "Input signal",
                    current,
                    vec![(
                        "Input",
                        input(&form.input_file, form.input_separator, &form.input_skip, 1),
                    )],
                ),
                panel(
                    "Output signal",
                    voltage,
                    vec![(
                        "Output",
                        input(
                            &form.output_file,
                            form.output_separator,
                            &form.output_skip,
                            1,
                        ),
                    )],
                ),
                panel(
                    "Transfer function",
                    ("Response", ""),
                    vec![("Transfer function", output)],
                ),
            ],
            Job::Resampling(form) => {
                let source = form.source.trim();
                let file = if source.ends_with(&format!("/{name}")) {
                    source.to_owned()
                } else {
                    format!("{source}/{name}")
                };
                let original = input(&file, form.separator, &form.skip_lines, 1);
                vec![panel(
                    "Signal",
                    ("Value", ""),
                    vec![("Original", original), ("Resampled", output)],
                )]
            }
            Job::Diamond(form) => {
                let mut panels = Vec::new();
                if form.tracks == Tracks::Parallel {
                    let file = format!("{}/{name}", form.input_dir.trim());
                    let raw = input(&file, Separator::Whitespace, &form.skip_lines, 1);
                    let dt = parse_float(&form.dt).unwrap_or(1.0);
                    let seen = raw
                        .iter()
                        .enumerate()
                        .map(|(i, p)| (i as f64 * dt, p.1))
                        .collect();
                    panels.push(panel("Input current", current, vec![("Input", seen)]));
                }
                panels.push(panel("Output current", current, vec![("Output", output)]));
                panels
            }
        };
        Ok(Waveform {
            file: name.clone(),
            index,
            count: names.len(),
            panels: panels
                .into_iter()
                .filter(|p| !p.series.is_empty())
                .collect(),
        })
    }

    /// The measurements of an analysis, as histograms. Empty for other runs
    /// and for quantities that were not measured.
    pub fn measurements(&self, id: &str) -> Result<Vec<Measurement>> {
        let plots = self.run_dir(id)?.join("plots");
        let clean = MEASURES
            .iter()
            .map(|(n, t, _)| (HistogramGroup::Clean, format!("hist{n}.C"), *t));
        let noisy = MEASURES
            .iter()
            .map(|(n, t, _)| (HistogramGroup::Noisy, format!("hist{n}_noise.C"), *t));
        let jitter = [
            ("JitterLE.C", "Jitter, leading edge"),
            ("JitterCFD.C", "Jitter, CFD"),
            ("JitterRM.C", "Jitter, ARC"),
            ("rms_noise.C", "Noise RMS"),
        ]
        .into_iter()
        .map(|(f, t)| (HistogramGroup::Jitter, f.to_owned(), t));

        Ok(clean
            .chain(noisy)
            .chain(jitter)
            .filter_map(|(group, name, title)| {
                let histogram =
                    Histogram::parse(&std::fs::read_to_string(plots.join(&name)).ok()?)?;
                let (mean, sigma) = histogram.stats()?;
                Some(Measurement {
                    group,
                    title: title.to_owned(),
                    file: format!("plots/{name}"),
                    mean,
                    sigma,
                    histogram: histogram.compact(MAX_BARS),
                })
            })
            .collect())
    }
}
