//! What the plumbing switches on in every runtime the engine installs.

use super::Runtime;

/// The plumbing's switches (the profilers a client asked for) for each runtime that is installed from now on.
pub(crate) trait RuntimeArming {
    fn arm(&self, runtime: &mut Runtime);
}
