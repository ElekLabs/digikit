//! The host paths the engine reads from, given at construction.

use std::path::PathBuf;

/// Where the host keeps what the engine needs: the repository the module library and device files come from, and the cache of
/// patched images.
#[derive(Clone, Debug, Default)]
pub struct EnvPaths {
    /// `Config::repo_root`.
    pub repo_root: Option<PathBuf>,
    /// `Config::runtime_cache_dir`.
    pub runtime_cache_dir: Option<PathBuf>,
    /// `Config::run_dir`: the cards a load builds live below it (`cards::CardPaths`).
    pub run_dir: PathBuf,
}
