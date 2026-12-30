//! The one atomic file write of the app: a reader of the file never sees half of it.
use super::document::problem;
use std::{
    fs::File,
    io::{self, Write},
    path::Path,
};
use tempfile::NamedTempFile;

/// Write `bytes` as `dir/name`: a temp file in `dir`, fsynced, renamed over the name, the folder fsynced.
pub(crate) fn write(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let mut tmp = NamedTempFile::new_in(dir).map_err(problem)?;
    tmp.write_all(bytes).map_err(problem)?;
    tmp.as_file().sync_all().map_err(problem)?;
    tmp.persist(dir.join(name)).map_err(problem)?;
    sync_folder(dir).map_err(problem)
}

pub(super) fn sync_folder(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}
