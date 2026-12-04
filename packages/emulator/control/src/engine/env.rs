//! The host paths the engine reads from, given at construction.

use std::path::PathBuf;

/// Where the host keeps what the engine needs: the repository the module library and device files come from, and the cache of
/// patched images.
#[derive(Clone, Debug, Default)]
pub(crate) struct EnvPaths {
    /// `Config::repo_root`.
    pub(crate) repo_root: Option<PathBuf>,
    /// `Config::runtime_cache_dir`.
    pub(crate) runtime_cache_dir: Option<PathBuf>,
}
