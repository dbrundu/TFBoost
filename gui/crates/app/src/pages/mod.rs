pub mod analysis;
pub mod deconvolution;
pub mod diamond;
pub mod resampling;
pub mod run;
pub mod runs;

use domain::analysis::Separator;

fn separators() -> Vec<(Separator, &'static str)> {
    Separator::ALL.iter().map(|s| (*s, s.label())).collect()
}
