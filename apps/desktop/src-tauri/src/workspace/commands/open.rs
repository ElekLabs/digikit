use super::super::{
    bundle::{OpenWorkspace, open_at},
    create::{Create, create},
    document::MANIFEST,
    settle::settle,
    working,
};
use super::{blocking::run, places::places};
use crate::state_dirs::StateDirs;
use std::path::PathBuf;
use tauri::State;

/// Read a location: the document, and whether the workspace's working folder holds work the saved folder does not (the recovery offer).
/// Nothing is written.
#[tauri::command]
pub(crate) async fn workspace_open(
    dirs: State<'_, StateDirs>,
    file: PathBuf,
) -> Result<OpenWorkspace, String> {
    let dirs = dirs.inner().clone();
    run(move || {
        let root = if file.is_dir() {
            &file
        } else if file.file_name().is_some_and(|n| n == MANIFEST) {
            file.parent()
                .ok_or("the workspace file needs a parent folder")?
        } else {
            return Err(
                "select workspace.json to open a workspace, or use Open capture for a recording"
                    .into(),
            );
        };
        let places = places(&dirs, root)?;
        let mut opened = open_at(&places.saved)?;
        opened.recovery = working::recovery(&places.working, &places.saved, &opened.document);
        settle(&mut opened, &places);
        Ok(opened)
    })
    .await
}

#[tauri::command]
pub(crate) async fn workspace_create(
    host: State<'_, crate::Host>,
    dirs: State<'_, StateDirs>,
    mut input: Create,
) -> Result<OpenWorkspace, String> {
    let handle = host.handle.clone();
    let library = dirs.library();
    run(move || {
        input.prepare(&library, crate::firmware::package_bytes)?;
        create(&handle, input)
    })
    .await
}
