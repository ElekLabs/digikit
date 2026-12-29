//! The built report page of a checkout.

use std::{fs, path::Path};

const BUILT: &str = "apps/desktop/ui/dist-report/index.html";

/// The page that `html` results are made from; it is a build output.
pub fn report_page(root: &Path) -> Result<String, String> {
    fs::read_to_string(root.join(BUILT)).map_err(|_| {
        format!("The report page is not built. Build it: pnpm nx:pilot run @digi/desktop:dsp-report ({BUILT})")
    })
}
