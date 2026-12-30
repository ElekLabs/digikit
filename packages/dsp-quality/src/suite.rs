//! A baseline run over modules: what is measured, and the files of its results.

mod assemble;
mod captured;
mod conformance;
mod declare;
mod find;
mod module_cases;
mod recorded_cases;
mod module_run;
mod own_cases;
mod page;
mod stamp;

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{
    Format,
    control::Control,
    motion::ParameterPath,
    output::publish,
    parallel::in_order,
    plan::TestPlan,
    result::{Look, Report, ReportSet, emit},
};
pub use captured::write_captured;
pub use declare::{Declaration, declare, stock};
pub use find::source_digest;
pub use module_cases::{ModuleCases, Pinned, run_cases};
pub use recorded_cases::judge_cases;
pub use page::report_page;

/// How a run is made.
#[derive(Clone, Copy, Debug)]
pub struct BaselineOptions {
    pub path: ParameterPath,
    /// One device, one sound, shorter checks: for use in a check of one module.
    pub quick: bool,
    /// Modules that run at the same time.
    pub modules: usize,
    /// Renders of one module that run at the same time.
    pub jobs: usize,
}

impl Default for BaselineOptions {
    fn default() -> Self {
        Self {
            path: ParameterPath::Device,
            quick: false,
            modules: 3,
            jobs: 3,
        }
    }
}

/// Run `plans` (made from the declarations of `declare`) over `ids` (all machines and effects when empty). An error when a
/// named module cannot be loaded, a plan is missing or the run is cancelled; what stops one device is part of that module's
/// result.
pub fn run_baseline(
    root: &Path,
    ids: &[String],
    plans: &[TestPlan],
    options: BaselineOptions,
    control: &Control,
) -> Result<Vec<Report>, String> {
    if plans.iter().any(|plan| plan.quick != options.quick) {
        return Err("The test plan is not of this kind of run: quick or full.".into());
    }
    let found = find::modules(root, ids)?;
    in_order(options.modules, &found, |module| {
        module_run::run(module, plans, options, control)
    })
}

/// Write `baseline.<format>` into `out` for each of `formats`.
pub fn write_baseline(
    set: &ReportSet,
    out: &Path,
    formats: &[Format],
    template: Option<&str>,
    look: Look,
) -> Result<Vec<PathBuf>, String> {
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    formats
        .iter()
        .map(|&format| {
            let text = emit(set, format, template, look)?;
            let path = out.join(format!("baseline.{}", format.name()));
            publish(&path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(path)
        })
        .collect()
}
