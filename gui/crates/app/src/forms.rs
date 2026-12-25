//! What the user typed, kept while they move between pages.

use domain::Job;
use domain::analysis::AnalysisForm;
use domain::tools::{DeconvolutionForm, DiamondForm, ResamplingForm};
use domain::validate::FieldError;
use leptos::prelude::*;

#[derive(Clone, Copy)]
pub struct Forms {
    pub analysis: RwSignal<AnalysisForm>,
    pub deconvolution: RwSignal<DeconvolutionForm>,
    pub resampling: RwSignal<ResamplingForm>,
    pub diamond: RwSignal<DiamondForm>,
}

impl Forms {
    pub fn provide() {
        provide_context(Self {
            analysis: RwSignal::default(),
            deconvolution: RwSignal::default(),
            resampling: RwSignal::default(),
            diamond: RwSignal::default(),
        });
    }

    /// Puts an earlier run's settings back in its form.
    pub fn load(&self, job: Job) {
        match job {
            Job::Analysis(form) => self.analysis.set(form),
            Job::Deconvolution(form) => self.deconvolution.set(form),
            Job::Resampling(form) => self.resampling.set(form),
            Job::Diamond(form) => self.diamond.set(form),
        }
    }
}

/// The state of the form on the page: its `.cfg` file, or its problems.
#[derive(Clone, Copy)]
pub struct Check {
    pub config: Memo<Result<String, Vec<FieldError>>>,
    /// Problems only the server can see, such as a missing file.
    pub server: RwSignal<Vec<FieldError>>,
    /// Empty fields are only pointed out once the user tried to run.
    pub attempted: RwSignal<bool>,
}

impl Check {
    pub fn provide(job: Signal<Job>) -> Self {
        let check = Self {
            config: Memo::new(move |_| job.with(Job::config)),
            server: RwSignal::default(),
            attempted: RwSignal::new(false),
        };
        // Any change may solve what the server found.
        Effect::new(move |before: Option<()>| {
            job.track();
            if before.is_some() {
                check.server.set(Vec::new());
            }
        });
        provide_context(check);
        check
    }

    /// Every problem to show now.
    pub fn problems(&self) -> Vec<FieldError> {
        let mut all = self
            .config
            .with(|c| c.as_ref().err().cloned().unwrap_or_default());
        all.extend(self.server.get());
        all
    }

    pub fn message(&self, field: &str, empty: bool) -> Option<String> {
        if empty && !self.attempted.get() {
            return None;
        }
        self.problems()
            .into_iter()
            .find(|p| p.field == field)
            .map(|p| p.message)
    }
}
