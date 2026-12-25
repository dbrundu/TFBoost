//! The analysis form and its `configuration.cfg`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::circuit::Readout;
use crate::libconfig::Cfg;
use crate::validate::{Checker, FieldError};

/// How the columns of a text file are separated. TFBoost takes a set of
/// characters and skips empty columns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Separator {
    /// Spaces or tabs, which also covers LTspice exports.
    #[default]
    Whitespace,
    Comma,
    Semicolon,
}

impl Separator {
    pub const ALL: [Self; 3] = [Self::Whitespace, Self::Comma, Self::Semicolon];

    pub fn label(self) -> &'static str {
        match self {
            Self::Whitespace => "Spaces or tabs",
            Self::Comma => "Commas",
            Self::Semicolon => "Semicolons",
        }
    }

    pub fn chars(self) -> &'static str {
        match self {
            Self::Whitespace => " \t",
            Self::Comma => ",",
            Self::Semicolon => ";",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Noise {
    #[default]
    None,
    White,
    Red,
    Files,
}

impl Noise {
    pub const ALL: [Self; 4] = [Self::None, Self::White, Self::Red, Self::Files];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::White => "Simulated, white",
            Self::Red => "Simulated, red",
            Self::Files => "From files",
        }
    }
}

/// The analysis form as typed. Numbers stay text until they are checked, so
/// the page never rewrites what the user entered.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnalysisForm {
    pub input_dir: String,
    pub extension: String,
    pub separator: Separator,
    pub skip_lines: String,
    pub column: String,
    pub max_files: String,
    pub offset: String,
    pub scale: String,
    pub same_curve: bool,
    pub same_curve_file: String,

    pub readout: Readout,
    /// Circuit parameters by `.cfg` key.
    pub params: BTreeMap<String, String>,
    pub tf_file: String,
    pub tf_skip_lines: String,
    pub samples: String,
    pub dt: String,

    pub noise: Noise,
    pub noise_sigma: String,
    pub noise_correlation: String,
    pub noise_dir: String,

    pub time_digitization: bool,
    pub random_phase: bool,
    pub sampling_dt: String,
    pub voltage_digitization: bool,
    pub adc_max: String,
    pub adc_bits: String,

    pub le_threshold: String,
    pub cfd_fraction: String,
    pub arc_delay: String,
    pub fit_half_width: String,
    pub reject_clean: String,
    pub reject_noisy: String,
    pub linear_fit: bool,
    pub gaussian_fit: bool,

    pub time_reference: bool,
    pub time_reference_sigma: String,
    pub low_pass: bool,
    pub low_pass_noise_only: bool,
    pub low_pass_order: String,
    pub low_pass_frequency: String,

    pub save_waveforms: bool,
    pub histogram_bins: String,
}

impl Default for AnalysisForm {
    fn default() -> Self {
        let s = str::to_owned;
        let readout = Readout::default();
        Self {
            input_dir: String::new(),
            extension: s(".txt"),
            separator: Separator::default(),
            skip_lines: s("0"),
            column: s("1"),
            max_files: s("25000"),
            offset: s("0"),
            scale: s("1"),
            same_curve: false,
            same_curve_file: String::new(),
            readout,
            params: default_params(readout),
            tf_file: String::new(),
            tf_skip_lines: s("0"),
            samples: s(readout.default_samples()),
            dt: s("1e-12"),
            noise: Noise::default(),
            noise_sigma: s("0.0028"),
            noise_correlation: s("0.985"),
            noise_dir: String::new(),
            time_digitization: true,
            random_phase: false,
            sampling_dt: s("20e-12"),
            voltage_digitization: true,
            adc_max: s("0.01"),
            adc_bits: s("8"),
            le_threshold: s("0.01"),
            cfd_fraction: s("0.35"),
            arc_delay: s(readout.default_arc_delay()),
            fit_half_width: s("5"),
            reject_clean: s("0"),
            reject_noisy: s("0"),
            linear_fit: true,
            gaussian_fit: true,
            time_reference: false,
            time_reference_sigma: s("15e-12"),
            low_pass: false,
            low_pass_noise_only: false,
            low_pass_order: s("2"),
            low_pass_frequency: s("1e9"),
            save_waveforms: true,
            histogram_bins: s("200"),
        }
    }
}

fn default_params(readout: Readout) -> BTreeMap<String, String> {
    readout
        .params()
        .iter()
        .map(|p| (p.key.to_owned(), p.default.to_owned()))
        .collect()
}

/// The number of samples TFBoost really uses: the next power of two.
pub fn effective_samples(samples: i64) -> i64 {
    u64::try_from(samples)
        .ok()
        .and_then(u64::checked_next_power_of_two)
        .and_then(|n| i64::try_from(n).ok())
        .unwrap_or(0)
}

impl AnalysisForm {
    /// Changes the readout and loads its circuit defaults. The number of
    /// samples and the ARC delay follow only if they are still the defaults
    /// of the previous readout.
    pub fn set_readout(&mut self, readout: Readout) {
        if readout == self.readout {
            return;
        }
        if self.samples == self.readout.default_samples() {
            readout.default_samples().clone_into(&mut self.samples);
        }
        if self.arc_delay == self.readout.default_arc_delay() {
            readout.default_arc_delay().clone_into(&mut self.arc_delay);
        }
        self.readout = readout;
        self.params = default_params(readout);
    }

    pub fn param(&self, key: &str) -> Option<&str> {
        self.params.get(key).map(String::as_str)
    }

    /// Checks the form and writes `configuration.cfg`.
    ///
    /// `OutputDirectory` is always `../`, the run's own directory: the
    /// programs mishandle absolute output paths (docs/gui/CONFIG.md).
    pub fn config(&self) -> Result<String, Vec<FieldError>> {
        let mut c = Checker::default();
        let readout = self.readout;

        // Input
        let input_dir = c.path(
            "input_dir",
            &self.input_dir,
            "the folder with the input signals",
        );
        let extension = self.extension.trim();
        c.require(
            !extension.is_empty(),
            "extension",
            "Enter the ending of the file names, such as .txt",
        );
        let skip = c.int("skip_lines", &self.skip_lines, 0, 1_000_000);
        let column = c.int("column", &self.column, 0, 1000);
        let max_files = c.int("max_files", &self.max_files, 1, i64::from(i32::MAX));
        let samples = c.int("samples", &self.samples, 2, 1 << 24);
        let effective = effective_samples(samples);
        let offset = c.int("offset", &self.offset, 0, effective - 1);
        let scale = c.float("scale", &self.scale, |v| v != 0.0, "different from 0");
        let same_file = if self.same_curve {
            let name = c.path(
                "same_curve_file",
                &self.same_curve_file,
                "the file to use for every event",
            );
            c.require(
                !name.contains('/'),
                "same_curve_file",
                "Enter a file name in the input folder, without its path",
            );
            name
        } else {
            String::new()
        };

        // Transfer function
        let dt = c.positive("dt", &self.dt);
        let params: Vec<(&str, f64)> = readout
            .params()
            .iter()
            .map(|p| {
                (
                    p.key,
                    c.positive(p.key, self.param(p.key).unwrap_or_default()),
                )
            })
            .collect();
        let tf = (readout == Readout::FromFile).then(|| {
            (
                c.path("tf_file", &self.tf_file, "the transfer function file"),
                c.int("tf_skip_lines", &self.tf_skip_lines, 0, 1_000_000),
            )
        });

        // Noise. Fields that are off keep a valid stand-in: the program reads
        // every key whether it uses it or not.
        let simulated = matches!(self.noise, Noise::White | Noise::Red);
        let sigma = if simulated {
            c.not_negative("noise_sigma", &self.noise_sigma)
        } else {
            0.0
        };
        let correlation = if self.noise == Noise::Red {
            c.float(
                "noise_correlation",
                &self.noise_correlation,
                |v| (0.0..1.0).contains(&v),
                "from 0 to less than 1",
            )
        } else {
            0.0
        };
        let noise_dir = if self.noise == Noise::Files {
            // The program appends the file name directly.
            let dir = c.path(
                "noise_dir",
                &self.noise_dir,
                "the folder with the noise files",
            );
            format!("{}/", dir.trim_end_matches('/'))
        } else {
            String::new()
        };

        // Digitization
        let window = dt * (effective - 1).max(1) as f64;
        let sampling_dt = if self.time_digitization {
            c.float(
                "sampling_dt",
                &self.sampling_dt,
                |v| v > 0.0 && v < window,
                "greater than 0 and shorter than the signal",
            )
        } else {
            dt
        };
        let (adc_max, adc_bits) = if self.voltage_digitization {
            (
                c.positive("adc_max", &self.adc_max),
                c.int("adc_bits", &self.adc_bits, 1, 24),
            )
        } else {
            (1.0, 8)
        };

        // Measurements
        let le = c.positive("le_threshold", &self.le_threshold);
        let cfd = c.float(
            "cfd_fraction",
            &self.cfd_fraction,
            |v| v > 0.0 && v < 1.0,
            "between 0 and 1",
        );
        let arc = c.positive("arc_delay", &self.arc_delay);
        let half_width = c.int("fit_half_width", &self.fit_half_width, 1, 100_000);
        let reject_clean = c.not_negative("reject_clean", &self.reject_clean);
        let reject_noisy = c.not_negative("reject_noisy", &self.reject_noisy);
        let bins = c.int("histogram_bins", &self.histogram_bins, 1, 100_000);

        // Other options
        let reference = if self.time_reference {
            c.positive("time_reference_sigma", &self.time_reference_sigma)
        } else {
            0.0
        };
        let (order, frequency) = if self.low_pass {
            (
                c.int("low_pass_order", &self.low_pass_order, 1, 20),
                c.positive("low_pass_frequency", &self.low_pass_frequency),
            )
        } else {
            (1, 1e9)
        };
        let noise_only = self.low_pass && self.low_pass_noise_only;
        c.require(
            !noise_only || simulated,
            "low_pass_noise_only",
            "Only simulated noise can be filtered on its own",
        );

        c.finish(())?;

        let mut cfg = Cfg::new("TFBoost analysis, written by the TFBoost GUI");
        cfg.section("Input and output")
            .string("InputDirectory", &input_dir)
            .string("OutputDirectory", "../")
            .string("InputFileExtension", extension)
            .int("NlinesToSkip", skip)
            .string("token", self.separator.chars())
            .int("column", column)
            .int("MaxInputFiles", max_files)
            .int("offset", offset)
            .float("scale_factor", scale)
            .bool("UseSameCurve", self.same_curve)
            .string("FileName", &same_file)
            // Counted from 1: the first event gives the summary plot.
            .int("IdxConvtoSave", 1)
            .bool("SaveSinglePlotConvolution", true)
            .bool("SaveConvDataToFile", self.save_waveforms);
        cfg.section("Digitization")
            .bool("MakeTimeDigitization", self.time_digitization)
            .bool("randomphase", self.random_phase)
            .bool("MakeVoltageDigitization", self.voltage_digitization)
            .float("ADCmin", 0.0)
            .float("ADCmax", adc_max)
            .int("ADCnbits", adc_bits);
        cfg.section("Measurements")
            .float("LE_reject_nonoise", reject_clean)
            .float("LE_reject_noise", reject_noisy)
            .bool("MakeLinearFitNearThreshold", self.linear_fit)
            .bool("MakeGaussianFitNearVmax", self.gaussian_fit)
            .bool("MakeTheoreticalTOA", false)
            .bool("TOTcorrection", false)
            .float("TOT_a", 0.0)
            .float("TOT_b", 0.0);
        cfg.section("Noise")
            .bool("DoMeasurementsWithNoise", self.noise != Noise::None)
            .bool("AddSimulatedNoise", simulated)
            .bool("UseRedNoise", self.noise == Noise::Red)
            .bool("AddNoiseFromFiles", self.noise == Noise::Files)
            .string("NoiseDirectory", &noise_dir)
            .bool("LandauFluctuation", false)
            .float("landaufactor_mean", 1.0)
            .float("landaufactor_sigma", 0.0)
            .bool("TimeReferenceResolution", self.time_reference)
            .float("timeref_sigma", reference)
            .bool("LowPassFilter", self.low_pass)
            .bool("FilterOnlyNoise", noise_only)
            .float("LowPassFrequency", frequency)
            .int("LowPassOrder", order);
        cfg.section("Debug plots")
            .bool("PlotRMfit", false)
            .bool("PlotLinFit", false)
            .bool("PlotGausFit", false)
            .int("DelayMonitoring", 0);
        cfg.section(&format!("Transfer function: {}", readout.label()))
            .bool("MakeConvolution", readout != Readout::None)
            .string("TransferFunction", readout.block())
            .string("TFFile", "");
        cfg.group(readout.block(), |g| {
            g.int("ID", readout.id());
            if let Some((file, skip)) = &tf {
                g.string("TFFile", file).int("NlinesToSkip", *skip);
            }
            g.int("Nsamples", samples)
                .int("Nbins", 50)
                .float("minplot", 0.0)
                .float("maxplot", readout.plot_range().min(window))
                .float("dT", dt)
                .float("LEthr", le)
                .float("CFD_fr", cfd)
                .float("sigma_noise", sigma)
                .float("r_rednoise", correlation)
                .float("sampling_dT", sampling_dt)
                .int("bound_fit", half_width)
                .float("RM_delay", arc);
            // Without a convolution the block's circuit values are never read.
            for (key, value) in &params {
                g.float(key, *value);
            }
        });
        cfg.section("Histograms. A maximum below the minimum means automatic limits");
        cfg.group("HistogramsPars", |g| {
            for (suffix, with) in [("", ""), ("_noise", " with noise")] {
                for (name, title, x) in MEASURES {
                    g.group(&format!("{name}{suffix}"), |h| {
                        h.float("min", 0.0)
                            .float("max", -1.0)
                            .int("Nbins", bins)
                            .string("title", &format!("{title}{with}"))
                            .string("xtitle", x)
                            .string("ytitle", "counts");
                    });
                }
            }
        });
        Ok(cfg.finish())
    }
}

/// Every measurement TFBoost histograms: name, title and axis title
/// (`tfboost/Initializer.h`).
pub const MEASURES: [(&str, &str, &str); 12] = [
    ("TOA_LE", "Time of arrival, leading edge", "Time (s)"),
    ("TOA_CFD", "Time of arrival, CFD", "Time (s)"),
    ("TOA_RM", "Time of arrival, ARC", "Time (s)"),
    ("Tpeak", "Time at peak", "Time (s)"),
    ("Vpeak", "Voltage at peak", "Voltage (V)"),
    (
        "dvdt_LE",
        "Slope at the leading-edge threshold",
        "Slope (uV/ps)",
    ),
    ("dvdt_CFD", "Slope at the CFD threshold", "Slope (uV/ps)"),
    ("dvdt_RM", "Slope at the ARC threshold", "Slope (uV/ps)"),
    (
        "VonThLE",
        "Voltage at the leading-edge threshold",
        "Voltage (V)",
    ),
    ("VonThCFD", "Voltage at the CFD threshold", "Voltage (V)"),
    ("VonThRM", "Voltage at the ARC threshold", "Voltage (V)"),
    ("TOT", "Time over threshold", "Time (s)"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> AnalysisForm {
        AnalysisForm {
            input_dir: "/data/input".into(),
            ..AnalysisForm::default()
        }
    }

    fn fields(form: &AnalysisForm) -> Vec<String> {
        form.config()
            .unwrap_err()
            .into_iter()
            .map(|e| e.field)
            .collect()
    }

    #[test]
    fn a_fresh_form_only_lacks_its_input() {
        assert_eq!(fields(&AnalysisForm::default()), ["input_dir"]);
    }

    #[test]
    fn every_readout_writes_its_own_block() {
        for readout in Readout::ALL {
            let mut f = form();
            f.set_readout(readout);
            f.tf_file = "/data/tf.txt".into();
            let cfg = f.config().unwrap();
            assert!(cfg.contains(&format!("TransferFunction = \"{}\";", readout.block())));
            assert!(cfg.contains(&format!(
                "\n{} : {{\n    ID = {};",
                readout.block(),
                readout.id()
            )));
            assert!(cfg.contains(&format!("MakeConvolution = {};", readout != Readout::None)));
            for p in readout.params() {
                assert!(
                    cfg.contains(&format!("\n    {} = ", p.key)),
                    "{readout:?} {}",
                    p.key
                );
            }
        }
    }

    /// Every key `ConfigParser.h` reads must be there: a missing one aborts
    /// the program. The list comes from the header itself.
    #[test]
    fn has_every_key_the_program_reads() {
        let header = include_str!("../../../../tfboost/ConfigParser.h");
        let cfg = form().config().unwrap();
        let mut seen = 0;
        for (marker, indent) in [("cfg_root[\"", ""), ("cfg_tf[\"", "    ")] {
            for part in header.split(marker).skip(1) {
                let key = part.split('"').next().unwrap();
                let opens = format!("\n{indent}{key} = ");
                let group = format!("\n{indent}{key} : ");
                assert!(
                    cfg.contains(&opens) || cfg.contains(&group),
                    "missing {key}"
                );
                seen += 1;
            }
        }
        assert!(seen > 50, "found only {seen} keys: has the header changed?");
    }

    #[test]
    fn whole_numbers_become_floats_where_needed() {
        let mut f = form();
        f.scale = "2".into();
        f.reject_clean = "0".into();
        let cfg = f.config().unwrap();
        assert!(cfg.contains("scale_factor = 2.0;"));
        assert!(cfg.contains("LE_reject_nonoise = 0.0;"));
        assert!(cfg.contains("MaxInputFiles = 25000;"));
    }

    #[test]
    fn noise_from_files_is_measured() {
        let mut f = form();
        f.noise = Noise::Files;
        assert_eq!(fields(&f), ["noise_dir"]);
        f.noise_dir = "/data/noise".into();
        let cfg = f.config().unwrap();
        assert!(cfg.contains("DoMeasurementsWithNoise = true;"));
        assert!(cfg.contains("AddSimulatedNoise = false;"));
        assert!(cfg.contains("NoiseDirectory = \"/data/noise/\";"));
    }

    #[test]
    fn switched_off_options_are_not_checked() {
        let mut f = form();
        f.voltage_digitization = false;
        f.adc_max = "oops".into();
        f.low_pass_frequency = String::new();
        assert!(f.config().is_ok());
        f.low_pass = true;
        assert_eq!(fields(&f), ["low_pass_frequency"]);
    }

    #[test]
    fn reports_every_problem_at_once() {
        let mut f = form();
        f.dt = "0".into();
        f.cfd_fraction = "1.2".into();
        f.offset = "16384".into();
        f.params.insert("Rf".into(), "x".into());
        assert_eq!(fields(&f), ["offset", "dt", "Rf", "cfd_fraction"]);
    }

    #[test]
    fn changing_readout_keeps_what_the_user_typed() {
        let mut f = form();
        f.set_readout(Readout::ChargeAmplifier);
        assert_eq!(f.samples, "262144");
        assert_eq!(f.param("Rf"), Some("3e6"));
        f.samples = "4096".into();
        f.set_readout(Readout::SingleStage);
        assert_eq!(f.samples, "4096");
        assert_eq!(f.arc_delay, "200e-12");
    }

    #[test]
    fn samples_round_up_like_the_program() {
        assert_eq!(effective_samples(16384), 16384);
        assert_eq!(effective_samples(10_000), 16384);
    }

    #[test]
    fn old_saved_forms_still_load() {
        let f: AnalysisForm = serde_json::from_str(r#"{"input_dir":"/x"}"#).unwrap();
        assert_eq!(f.dt, "1e-12");
    }
}
