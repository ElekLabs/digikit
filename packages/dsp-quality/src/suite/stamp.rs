//! The stamp of what a result of a module was measured from: the module's folder, the test plans that were run, what each
//! device's rig runs (the module with the SDK, the effect or machine service and its adapter, as the rig assembles them) and
//! the measuring tool. Another stamp now says that a result is outdated.

use std::{fs, path::Path};

use sha2::{Digest, Sha256};

use crate::{QualityModule, plan::TestPlan, subject};

#[cfg(test)]
mod tests;

/// The measuring tool (build.rs).
const TOOL: &str = env!("DSP_QUALITY_SRC_ID");

pub(super) fn of(module: &QualityModule, plans: &[TestPlan]) -> Result<String, String> {
    let mut hash = Sha256::new();
    hash.update(TOOL);
    hash.update(folder(module.dir())?);
    hash.update(planned(plans, module.id())?);
    for device in module.devices() {
        // a build that fails is a state of the sources too
        let built = subject::build_hash(module, device).unwrap_or_else(|error| error);
        hash.update(format!("\n{device}:{built}"));
    }
    Ok(format!("{:x}", hash.finalize()))
}

/// The plans of `module`, as they were read. A test file counts by the plans it makes, not by its text.
fn planned(plans: &[TestPlan], module: &str) -> Result<Vec<u8>, String> {
    let mine: Vec<&TestPlan> = plans.iter().filter(|plan| plan.module == module).collect();
    serde_json::to_vec(&mine).map_err(|e| e.to_string())
}

/// Every file of a module folder but its build output, its DSP test files and hidden files, in name order. Its other tests
/// count: they hold the conformance cases.
fn folder(dir: &Path) -> Result<String, String> {
    fn walk(root: &Path, dir: &Path, hash: &mut Sha256) -> std::io::Result<()> {
        let mut paths = fs::read_dir(dir)?
            .map(|entry| Ok(entry?.path()))
            .collect::<std::io::Result<Vec<_>>>()?;
        paths.sort();
        for path in paths {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let built = dir == root && name == "build";
            if name.starts_with('.') || built || path == root.join("tests/dsp") {
                continue;
            }
            if path.is_dir() {
                walk(root, &path, hash)?;
            } else {
                let relative = path.strip_prefix(root).unwrap_or(&path);
                hash.update(relative.to_string_lossy().as_bytes());
                let bytes = fs::read(&path)?;
                hash.update((bytes.len() as u64).to_le_bytes());
                hash.update(bytes);
            }
        }
        Ok(())
    }
    let mut hash = Sha256::new();
    walk(dir, dir, &mut hash).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(format!("{:x}", hash.finalize()))
}
