//! `patchkit-tools size-budget`: one committed number per size that must not grow unseen (docs/ENGINEERING.md "Size budget"): the
//! flashed part per device, the system package and each service file.

mod baseline;
mod items;
mod merge_base;
mod report;
mod run;
mod symbols;

pub use run::run;
