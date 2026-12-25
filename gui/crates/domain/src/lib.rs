//! Pure logic of the TFBoost GUI. No IO and no async, so it builds for the
//! browser and the server alike: the `.cfg` text shown in the page is produced
//! by the same code that writes the file.

pub mod analysis;
pub mod circuit;
pub mod histogram;
pub mod job;
pub mod libconfig;
pub mod number;
pub mod plot;
pub mod progress;
pub mod signal;
pub mod tools;
pub mod validate;
pub mod views;

pub use job::Job;
pub use validate::FieldError;
