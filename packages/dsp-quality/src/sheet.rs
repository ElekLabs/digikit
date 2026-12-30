//! The page of a baseline run over modules: an overview of module by check, the likely faults with picture and sound, and the
//! tables of all values.

mod captured;
mod example;
mod find;
mod media;
mod module_run;
mod overview;
mod page;
mod picture;
mod tables;

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::json;

use crate::{motion::ParameterPath, output::publish, parallel::in_order};
pub use captured::write_captured;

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

/// Run the baseline over `ids` (all machines and effects when empty) and write `baseline.html`, `baseline.json` and `wav/`
/// into `out`.
pub fn write_baseline(
    root: &Path,
    ids: &[String],
    out: &Path,
    options: BaselineOptions,
) -> Result<PathBuf, String> {
    fs::create_dir_all(out.join("wav")).map_err(|e| format!("{}: {e}", out.display()))?;
    let found = find::modules(root, ids)?;
    let runs = in_order(options.modules, &found, |module| {
        let run = module_run::run(module, out, options);
        eprintln!("{}: {:.1} s", run.id, run.seconds);
        Ok(run)
    })?;
    let data = json!({
        "path": options.path,
        "quick": options.quick,
        "takes": runs.iter().flat_map(|r| &r.rows).collect::<Vec<_>>(),
        "readings": runs.iter().flat_map(|r| &r.readings).collect::<Vec<_>>(),
        "failed": runs.iter().flat_map(|r| &r.failed).collect::<Vec<_>>(),
        "seconds": runs.iter().map(|r| (&r.id, r.seconds)).collect::<Vec<_>>(),
    });
    let data = serde_json::to_vec(&data).map_err(|e| e.to_string())?;
    let write = |name: &str, bytes: &[u8]| {
        let path = out.join(name);
        publish(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok::<_, String>(path)
    };
    write("baseline.json", &data)?;
    write("baseline.html", page::page(&runs, options).as_bytes())
}
