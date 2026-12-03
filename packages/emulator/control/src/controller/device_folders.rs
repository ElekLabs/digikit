//! The +Drive folder a card was built from, and the text of a path in a message.

use super::*;

/// Where the loaded card came from and whether a quit writes the firmware's changes back to it.
pub(super) struct CardFolder {
    pub(super) image: PathBuf,
    pub(super) dir: PathBuf,
    pub(super) sync: bool,
    /// Where exports and backups go (`card.load {export_out}`); default `$DIGI_PLUSDRIVE_OUT` or `out/plusdrive`.
    pub(super) out: Option<PathBuf>,
}

/// A path as shown in a log line: relative to the working directory when it is below it.
pub(super) fn display_path(path: &Path) -> String {
    std::env::current_dir()
        .ok()
        .and_then(|cwd| path.strip_prefix(cwd).ok().map(|p| p.display().to_string()))
        .unwrap_or_else(|| path.display().to_string())
}
