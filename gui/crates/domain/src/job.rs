//! A job: one program and the form that configures it.

use serde::{Deserialize, Serialize};

use crate::analysis::AnalysisForm;
use crate::tools::{DeconvolutionForm, DiamondForm, ResamplingForm};
use crate::validate::FieldError;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "form", rename_all = "snake_case")]
// One exists at a time: a box would only complicate it.
#[allow(clippy::large_enum_variant)]
pub enum Job {
    Analysis(AnalysisForm),
    Deconvolution(DeconvolutionForm),
    Resampling(ResamplingForm),
    Diamond(DiamondForm),
}

impl Job {
    pub fn title(&self) -> &'static str {
        match self {
            Self::Analysis(_) => "Analysis",
            Self::Deconvolution(_) => "Deconvolution",
            Self::Resampling(_) => "Resampling",
            Self::Diamond(_) => "3D diamond",
        }
    }

    /// A short lowercase name for the run's directory.
    pub fn slug(&self) -> &'static str {
        match self {
            Self::Analysis(_) => "analysis",
            Self::Deconvolution(_) => "deconvolution",
            Self::Resampling(_) => "resampling",
            Self::Diamond(_) => "3Ddiamond",
        }
    }

    /// The page with this job's form.
    pub fn page(&self) -> &'static str {
        match self {
            Self::Analysis(_) => "/",
            Self::Deconvolution(_) => "/deconvolution",
            Self::Resampling(_) => "/resampling",
            Self::Diamond(_) => "/diamond",
        }
    }

    /// The program, without its backend suffix (`_tbb`, `_cuda`, …).
    pub fn program(&self) -> &'static str {
        self.slug()
    }

    /// The file name the program has built in, below `../etc/`.
    pub fn config_name(&self) -> &'static str {
        match self {
            Self::Analysis(_) => "configuration.cfg",
            Self::Deconvolution(_) => "deconvolution.cfg",
            Self::Resampling(_) => "resampling.cfg",
            Self::Diamond(_) => "3Ddiamond.cfg",
        }
    }

    pub fn config(&self) -> Result<String, Vec<FieldError>> {
        match self {
            Self::Analysis(f) => f.config(),
            Self::Deconvolution(f) => f.config(),
            Self::Resampling(f) => f.config(),
            Self::Diamond(f) => f.config(),
        }
    }

    /// What the job works on, for the list of runs.
    pub fn subject(&self) -> &str {
        match self {
            Self::Analysis(f) => &f.input_dir,
            Self::Deconvolution(f) => &f.input_file,
            Self::Resampling(f) => &f.source,
            Self::Diamond(f) => &f.input_dir,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_names_match_the_programs() {
        let read = |source: &str| {
            source
                .split("../etc/")
                .nth(1)
                .and_then(|s| s.split('"').next())
                .unwrap()
                .to_owned()
        };
        let app = include_str!("../../../../tfboost/app/AnalysisApplication.h");
        assert_eq!(read(app), Job::Analysis(Default::default()).config_name());
        for (source, job) in [
            (
                include_str!("../../../../src/deconvolution.inl"),
                Job::Deconvolution(Default::default()),
            ),
            (
                include_str!("../../../../src/resampling.inl"),
                Job::Resampling(Default::default()),
            ),
            (
                include_str!("../../../../src/3Ddiamond.inl"),
                Job::Diamond(Default::default()),
            ),
        ] {
            assert_eq!(read(source), job.config_name());
        }
    }

    #[test]
    fn survives_a_round_trip() {
        let job = Job::Analysis(AnalysisForm::default());
        let json = serde_json::to_string(&job).unwrap();
        assert_eq!(serde_json::from_str::<Job>(&json).unwrap(), job);
    }
}
