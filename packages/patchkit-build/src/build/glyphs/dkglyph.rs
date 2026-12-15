//! The glyph JSON of a module: packages/dkglyph renders the default set with the module's `glyphs/` folder laid over it. The native build runs
//! `node` on its command line (as `build::wire` runs node for protobuf-es); the browser cannot, and passes JSON rendered in its worker.

use crate::error::*;
use std::path::Path;
use std::process::Command;

/// The JSON of `glyphs.mjs json --module <moddir>`, run once per call; `root` is the repository.
pub fn read_json(root: &Path, moddir: &Path) -> Result<String> {
    let run = Command::new("node")
        .arg(root.join("packages/dkglyph/cli/glyphs.mjs"))
        .arg("json")
        .arg("--module")
        .arg(moddir)
        .output()
        .map_err(|e| {
            err!("node: {e} (a module that includes dk_glyphs.h gets its glyph data from node)")
        })?;
    if !run.status.success() {
        return Err(err!(
            "the glyph renderer failed: {}",
            String::from_utf8_lossy(&run.stderr).trim()
        ));
    }
    String::from_utf8(run.stdout)
        .map_err(|e| err!("the glyph renderer wrote text that is not UTF-8: {e}"))
}
