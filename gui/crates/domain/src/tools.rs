//! The forms of the three helper programs and their `.cfg` files.
//!
//! Each run has its own directory, and the program starts in its `build/`.
//! Relative paths therefore stay inside the run: `../input` is where the
//! engine puts the files to work on.

use serde::{Deserialize, Serialize};

use crate::analysis::Separator;
use crate::libconfig::Cfg;
use crate::validate::{Checker, FieldError};

/// The number of samples in a file of the helper programs.
const MAX_SAMPLES: i64 = 1 << 24;

/// Finds the transfer function that turns a measured input into a measured
/// output.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeconvolutionForm {
    pub input_file: String,
    pub input_separator: Separator,
    pub input_skip: String,
    pub output_file: String,
    pub output_separator: Separator,
    pub output_skip: String,
    /// Multiplies the output signal, and so the transfer function.
    pub scale: String,
    pub samples: String,
    pub dt: String,
    pub filter: bool,
    pub filter_order: String,
    pub filter_frequency: String,
    pub name: String,
}

impl Default for DeconvolutionForm {
    fn default() -> Self {
        let s = str::to_owned;
        Self {
            input_file: String::new(),
            input_separator: Separator::default(),
            input_skip: s("0"),
            output_file: String::new(),
            output_separator: Separator::default(),
            output_skip: s("0"),
            scale: s("1"),
            samples: s("32768"),
            dt: s("1e-12"),
            filter: true,
            filter_order: s("10"),
            filter_frequency: s("10e9"),
            name: s("transfer_function"),
        }
    }
}

impl DeconvolutionForm {
    pub fn config(&self) -> Result<String, Vec<FieldError>> {
        let mut c = Checker::default();
        let input = c.path("input_file", &self.input_file, "the input signal");
        let input_skip = c.int("input_skip", &self.input_skip, 0, 1_000_000);
        let output = c.path("output_file", &self.output_file, "the output signal");
        let output_skip = c.int("output_skip", &self.output_skip, 0, 1_000_000);
        let scale = c.float("scale", &self.scale, |v| v != 0.0, "different from 0");
        let samples = c.int("samples", &self.samples, 16, MAX_SAMPLES);
        let dt = c.positive("dt", &self.dt);
        let (order, frequency) = if self.filter {
            (
                c.int("filter_order", &self.filter_order, 1, 20),
                c.positive("filter_frequency", &self.filter_frequency),
            )
        } else {
            (1, 1e9)
        };
        let name = self.name.trim();
        c.require(
            !name.is_empty()
                && !name.starts_with('.')
                && name
                    .chars()
                    .all(|ch| ch.is_alphanumeric() || "-_.".contains(ch)),
            "name",
            "Use letters, digits, dots, dashes and underscores",
        );
        c.finish(())?;

        let mut cfg = Cfg::new("TFBoost deconvolution, written by the TFBoost GUI");
        cfg.bool("Deconvolution", true)
            .string("InputFileCurrent", &input)
            .string("token1", self.input_separator.chars())
            .int("Nlinestoskip1", input_skip)
            .string("InputFileConvorTF", &output)
            .string("token2", self.output_separator.chars())
            .int("Nlinestoskip2", output_skip)
            .int("columnT", 0)
            .int("columnI", 1)
            .float("dT", dt)
            .int("Nsamples", samples)
            .int("offset", 0)
            .float("scale_factor", scale)
            .bool("filter", self.filter)
            .float("frequency", frequency)
            .int("order", order)
            .string("OutputDirectory", "../")
            .string("OutputFileName", name);
        Ok(cfg.finish())
    }
}

/// Puts signals on a new, uniform time step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResamplingForm {
    /// One file, or a folder with many.
    pub source: String,
    pub extension: String,
    pub separator: Separator,
    pub skip_lines: String,
    /// Multiplies the values.
    pub scale: String,
    pub samples: String,
    pub dt: String,
}

impl Default for ResamplingForm {
    fn default() -> Self {
        let s = str::to_owned;
        Self {
            source: String::new(),
            extension: s(".txt"),
            separator: Separator::default(),
            skip_lines: s("0"),
            scale: s("1"),
            samples: s("32768"),
            dt: s("1e-12"),
        }
    }
}

impl ResamplingForm {
    /// The program writes next to its input. The engine therefore links the
    /// files into the run's `input/`, and the originals are never touched.
    pub fn config(&self) -> Result<String, Vec<FieldError>> {
        let mut c = Checker::default();
        c.path("source", &self.source, "a file or a folder");
        let extension = self.extension.trim();
        c.require(
            !extension.is_empty(),
            "extension",
            "Enter the ending of the file names, such as .txt",
        );
        let skip = c.int("skip_lines", &self.skip_lines, 0, 1_000_000);
        let scale = c.float("scale", &self.scale, |v| v != 0.0, "different from 0");
        let samples = c.int("samples", &self.samples, 16, MAX_SAMPLES);
        let dt = c.positive("dt", &self.dt);
        c.finish(())?;

        let mut cfg = Cfg::new("TFBoost resampling, written by the TFBoost GUI");
        cfg.bool("SingleFile", false)
            .string("InputFileCurrent", "none")
            .string("InputDirectory", "../input")
            .string("file_extension", extension)
            .string("token", self.separator.chars())
            .int("Nlinestoskip", skip)
            .int("columnT", 0)
            .int("columnI", 1)
            .float("dT", dt)
            .int("Nsamples", samples)
            // Every file in ../input.
            .int("Nfiles", i64::from(i32::MAX))
            .float("scale_factor", scale);
        Ok(cfg.finish())
    }
}

/// How the tracks cross the detector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tracks {
    /// One current file per track and depth step.
    #[default]
    Arbitrary,
    /// One current file per track.
    Parallel,
}

/// Applies the resistive columns of an ideal 3D diamond detector to a set of
/// currents.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiamondForm {
    pub input_dir: String,
    pub prefix: String,
    pub tracks: Tracks,
    pub track_count: String,
    pub rn: String,
    pub rp: String,
    pub cd: String,
    pub steps: String,
    pub zin_file: String,
    pub samples: String,
    pub dt: String,
    pub skip_lines: String,
}

impl Default for DiamondForm {
    fn default() -> Self {
        let s = str::to_owned;
        Self {
            input_dir: String::new(),
            prefix: s("TCODE"),
            tracks: Tracks::default(),
            track_count: s("1000"),
            rn: s("100e3"),
            rp: s("100e3"),
            cd: s("30e-15"),
            steps: s("20"),
            zin_file: String::new(),
            samples: s("16384"),
            dt: s("1e-12"),
            skip_lines: s("0"),
        }
    }
}

/// Where the 3D diamond program puts its results, below its start directory.
pub const DIAMOND_DIR: &str = "3Ddiamond";

impl DiamondForm {
    pub fn config(&self) -> Result<String, Vec<FieldError>> {
        let mut c = Checker::default();
        let input = c.path("input_dir", &self.input_dir, "the folder with the currents");
        let prefix = self.prefix.trim();
        c.require(
            !prefix.contains('/'),
            "prefix",
            "Enter only the start of the file names, without a path",
        );
        let count = c.int("track_count", &self.track_count, 1, 10_000_000);
        let rn = c.positive("rn", &self.rn);
        let rp = c.positive("rp", &self.rp);
        let cd = c.positive("cd", &self.cd);
        let steps = c.int("steps", &self.steps, 1, 99);
        let arbitrary = self.tracks == Tracks::Arbitrary;
        let zin = if arbitrary {
            c.path(
                "zin_file",
                &self.zin_file,
                "the pulse response of the input impedance",
            )
        } else {
            String::new()
        };
        // Below 1000 dT the program's fixed delay doesn't fit the signal.
        let samples = c.int("samples", &self.samples, 2048, MAX_SAMPLES);
        let dt = c.positive("dt", &self.dt);
        let skip = c.int("skip_lines", &self.skip_lines, 0, 1_000_000);
        c.finish(())?;

        let mut cfg = Cfg::new("TFBoost 3D diamond model, written by the TFBoost GUI");
        cfg.bool("Convolution", true)
            .string("InputDirectory", &input)
            .string("OutputDirectory", DIAMOND_DIR)
            .string(
                "SumDirectory",
                &format!("{DIAMOND_DIR}/H3D_Currents/data_arbitrary"),
            )
            .string("Radice", prefix)
            .bool("ArbTracks", arbitrary)
            .int("NTracks", count)
            .float("dT", dt)
            .int("Nsamples", samples)
            .float("Rn", rn)
            .float("Rp", rp)
            .float("Cd", cd)
            .int("Ndz", steps)
            .bool("Zin", arbitrary)
            .string("ZinFile", &zin)
            .string("token", " \t")
            .int("columnT", 0)
            .int("columnI", 1)
            .int("columnIe", 2)
            .int("columnIh", 3)
            .int("Nlinestoskip", skip);
        Ok(cfg.finish())
    }

    /// Columns every current file needs: arbitrary tracks and unequal
    /// resistances also use the electron and hole currents.
    pub fn columns_needed(&self) -> usize {
        let same = crate::number::parse_float(&self.rn) == crate::number::parse_float(&self.rp);
        if self.tracks == Tracks::Arbitrary || !same {
            4
        } else {
            2
        }
    }

    /// The files the program will open, in its order.
    pub fn expected_files(&self) -> Vec<String> {
        let int = |t: &str| crate::number::parse_int(t).unwrap_or(0);
        let prefix = self.prefix.trim();
        let tracks = 1..=int(&self.track_count);
        match self.tracks {
            Tracks::Parallel => tracks.map(|t| format!("{prefix}{t}.txt")).collect(),
            Tracks::Arbitrary => (1..=int(&self.steps))
                .flat_map(|z| tracks.clone().map(move |t| (t, z)))
                .map(|(t, z)| format!("{prefix}{t}_z{z:02}.txt"))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `cfg_root["key"]` a program reads must be in its file.
    fn assert_has_keys(source: &str, cfg: &str) {
        let mut seen = 0;
        for part in source.split("cfg_root[\"").skip(1) {
            let key = part.split('"').next().unwrap();
            assert!(cfg.contains(&format!("\n{key} = ")), "missing {key}");
            seen += 1;
        }
        assert!(seen > 10);
    }

    #[test]
    fn deconvolution_config() {
        let mut f = DeconvolutionForm::default();
        assert_eq!(f.config().unwrap_err().len(), 2);
        f.input_file = "/data/in.txt".into();
        f.output_file = "/data/out.txt".into();
        let cfg = f.config().unwrap();
        assert_has_keys(include_str!("../../../../src/deconvolution.inl"), &cfg);
        assert!(cfg.contains("token1 = \" \\t\";"));
        assert!(cfg.contains("scale_factor = 1.0;"));
        f.scale = "2m".into();
        assert!(f.config().unwrap().contains("scale_factor = 0.002;"));
        f.scale = "0".into();
        assert_eq!(f.config().unwrap_err()[0].field, "scale");
        f.scale = "1".into();
        f.name = "../x".into();
        assert_eq!(f.config().unwrap_err()[0].field, "name");
    }

    #[test]
    fn resampling_config() {
        let f = ResamplingForm {
            source: "/data/a".into(),
            scale: "-1".into(),
            ..Default::default()
        };
        let cfg = f.config().unwrap();
        assert_has_keys(include_str!("../../../../src/resampling.inl"), &cfg);
        assert!(!cfg.contains("/data/a"));
        assert!(cfg.contains("scale_factor = -1.0;"));
    }

    #[test]
    fn diamond_config() {
        let mut f = DiamondForm {
            input_dir: "/data/i".into(),
            ..Default::default()
        };
        assert_eq!(f.config().unwrap_err()[0].field, "zin_file");
        f.zin_file = "/data/z.txt".into();
        let cfg = f.config().unwrap();
        assert_has_keys(include_str!("../../../../src/3Ddiamond.inl"), &cfg);
        assert!(cfg.contains("Zin = true;"));
        f.tracks = Tracks::Parallel;
        f.zin_file.clear();
        assert!(f.config().unwrap().contains("Zin = false;"));
    }

    #[test]
    fn diamond_files() {
        let mut f = DiamondForm {
            track_count: "2".into(),
            steps: "10".into(),
            samples: "2048".into(),
            ..Default::default()
        };
        let files = f.expected_files();
        assert_eq!(files.len(), 20);
        assert_eq!(
            (files[0].as_str(), files[19].as_str()),
            ("TCODE1_z01.txt", "TCODE2_z10.txt")
        );
        assert_eq!(f.columns_needed(), 4);
        f.tracks = Tracks::Parallel;
        assert_eq!(f.expected_files(), ["TCODE1.txt", "TCODE2.txt"]);
        assert_eq!(f.columns_needed(), 2);
    }
}
