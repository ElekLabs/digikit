use super::super::{document::problem, working::Places};
use crate::state_dirs::StateDirs;
use std::{fs, path::PathBuf};

/// The app's workspaces folder and the unsaved slot in it (neither need exist yet, the folder is created).
pub(super) fn paths(dirs: &StateDirs) -> Result<(PathBuf, PathBuf), String> {
    let parent = dirs.workspaces();
    fs::create_dir_all(&parent).map_err(problem)?;
    let parent = parent.canonicalize().map_err(problem)?;
    let slot = parent.join("unsaved");
    Ok((parent, slot))
}

/// The saved and working places of the workspace in `root`.
pub(super) fn places(dirs: &StateDirs, root: &std::path::Path) -> Result<Places, String> {
    let (workspaces, slot) = paths(dirs)?;
    Places::of(&workspaces, &slot, root)
}
