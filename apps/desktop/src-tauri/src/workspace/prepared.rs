//! Files a new card is prepared with before its first boot: the system package, the modules and their selection that the after-boot install
//! would put on the card over the runtime's protocol. The page works out the files (`workbench-core` `planCard`, laid out by `cardSeed`) and hands them
//! over as the paths of the card's +Drive folder; the card build (`build_card`) encodes `digikit/` into the module store, as it does for a folder of
//! the user's. Nothing here decides what to install.
use serde::Deserialize;
use std::{
    fs,
    path::{Component, Path, PathBuf},
};
use tempfile::TempDir;

use super::document::problem;

/// One file of the card's folder: its path relative to the folder, and its bytes.
#[derive(Deserialize)]
struct PreparedFile {
    name: String,
    bytes: Vec<u8>,
}

/// The files to add to the folder a card is built from.
#[derive(Default, Deserialize)]
#[serde(transparent)]
pub(super) struct Prepared(Vec<PreparedFile>);

impl Prepared {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// A folder with everything in `folder` and these files, ready to build a card from. `folder` itself is left as it was: its files are linked (or
    /// copied where the file system cannot link), and a prepared file replaces the linked one rather than writing through it.
    pub(super) fn stage(&self, folder: &Path) -> Result<TempDir, String> {
        let staged = tempfile::tempdir().map_err(problem)?;
        link_tree(folder, staged.path())?;
        for file in &self.0 {
            let target = staged.path().join(inside_store(&file.name)?);
            fs::create_dir_all(target.parent().ok_or("a prepared file has no folder")?)
                .map_err(problem)?;
            // a linked file shares its bytes with the original: replace the link
            match fs::remove_file(&target) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(problem(e)),
                _ => {}
            }
            fs::write(&target, &file.bytes).map_err(problem)?;
        }
        Ok(staged)
    }
}

/// The path of a prepared file: relative, inside the folder's `digikit/` (the module store), with no way out of it.
fn inside_store(name: &str) -> Result<PathBuf, String> {
    let path = Path::new(name);
    let plain = path.components().all(|c| matches!(c, Component::Normal(_)));
    if !plain || !path.starts_with("digikit") || path == Path::new("digikit") {
        return Err(format!(
            "{name} is not a file of the card's digikit/ folder"
        ));
    }
    Ok(path.to_path_buf())
}

/// `from` into `to`: folders made, files hard linked, or copied when the link fails.
fn link_tree(from: &Path, to: &Path) -> Result<(), String> {
    for entry in fs::read_dir(from).map_err(problem)? {
        let entry = entry.map_err(problem)?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type().map_err(problem)?;
        if kind.is_dir() {
            fs::create_dir_all(&target).map_err(problem)?;
            link_tree(&entry.path(), &target)?;
        } else if kind.is_file() && fs::hard_link(entry.path(), &target).is_err() {
            fs::copy(entry.path(), &target).map_err(problem)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
