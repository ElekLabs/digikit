use super::super::{
    bundle::{OpenWorkspace, WorkingCard},
    document::{Document, problem},
    mount::{CardOwner, Mount, Mounted, ResumePair, mount, resume_pair},
    working::Places,
};
use super::{blocking::run, places::paths};
use crate::state_dirs::StateDirs;
use digi_control::{cards::PRIVATE_CARD_MARKER, firmware::sha256_hex};
use serde_json::Value;
use std::{fs, path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Manager, State};
use tempfile::TempDir;

/// A refused mount: `kind` is what the page acts on (`firmware-missing`: offer Locate Firmware), `message` is for the Log.
#[derive(serde::Serialize)]
pub(crate) struct MountFailure {
    kind: &'static str,
    message: String,
}

impl MountFailure {
    pub(crate) fn firmware_missing() -> Self {
        Self {
            kind: "firmware-missing",
            message: "firmware not found; choose Locate firmware".into(),
        }
    }

    fn other(message: impl Into<String>) -> Self {
        Self {
            kind: "other",
            message: message.into(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Mounts(Mutex<Vec<TempDir>>);

/// Mount the working card of the workspace in `root` for the page's `document` (its firmware pin and checkpoint decide the card; it need not
/// be saved). The answer is the card and the firmware's place (it moved when the user located it). The snapshot pair of the saved running
/// state is read per load by `workspace_resume_pair`. No document: the page owns it. Nothing is written to the folder.
#[tauri::command]
pub(crate) async fn workspace_mount(
    app: AppHandle,
    dirs: State<'_, StateDirs>,
    root: PathBuf,
    document: Value,
    firmware: Option<PathBuf>,
) -> Result<Mount, MountFailure> {
    let dirs = dirs.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let root = root
            .canonicalize()
            .map_err(|e| MountFailure::other(problem(e)))?;
        let mut workspace = OpenWorkspace::new(
            root,
            Document::from_value(document).map_err(MountFailure::other)?,
        );
        let doc = &mut workspace.document;
        let pinned = doc
            .emulator()
            .map_err(|e| MountFailure::other(e.to_string()))?
            .firmware()
            .clone();
        let path = firmware.unwrap_or_else(|| pinned.path().to_path_buf());
        let source = fs::read(&path).map_err(|_| MountFailure::firmware_missing())?;
        if sha256_hex(&source) != pinned.sha256() {
            return Err(MountFailure::other(
                "this is not the firmware saved in this workspace; choose Locate firmware",
            ));
        }
        let firmware_path = if path == pinned.path() {
            path
        } else {
            dunce::canonicalize(&path).map_err(|e| MountFailure::other(problem(e)))?
        };
        let (workspaces, slot) = paths(&dirs).map_err(MountFailure::other)?;
        let places = Places::for_document(&workspaces, &slot, &workspace.root, &workspace.document)
            .map_err(MountFailure::other)?;
        let Mounted { dir, image } = mount(&workspace, &places).map_err(MountFailure::other)?;
        app.state::<Mounts>()
            .0
            .lock()
            .map_err(|e| MountFailure::other(problem(e)))?
            .push(dir);
        Ok(Mount::new(image, firmware_path))
    })
    .await
    .map_err(|e| MountFailure::other(problem(e)))?
}

#[tauri::command]
pub(crate) async fn workspace_release(
    app: AppHandle,
    host: State<'_, crate::Host>,
    card: PathBuf,
) -> Result<(), String> {
    let handle = host.handle.clone();
    run(move || {
        if handle.path().ok().as_ref() == Some(&card) {
            return Err("cannot release a card that is still mounted".into());
        }
        app.state::<Mounts>()
            .0
            .lock()
            .map_err(problem)?
            .retain(|dir| card.parent() != Some(dir.path()));
        Ok(())
    })
    .await
}

/// The saved running state of `document` as it is now, expanded into the folder of the mounted `card` as plain files, to offer a load
/// (`firmware.load {resume_pair}`): at each boot and reload, so a Save that wrote a newer pair is the one the next load offers. None when the
/// document does not restore its running state or the pair is gone (the card boots cold). Nothing is written to the workspace folder.
#[tauri::command]
pub(crate) async fn workspace_resume_pair(
    dirs: State<'_, StateDirs>,
    root: PathBuf,
    document: Value,
    card: PathBuf,
) -> Result<Option<ResumePair>, String> {
    let dirs = dirs.inner().clone();
    run(move || {
        let dir = card.parent().ok_or("no working card folder")?;
        if !dir.join(PRIVATE_CARD_MARKER).is_file() {
            return Err("not a workspace mount".into());
        }
        let root = root.canonicalize().map_err(problem)?;
        let workspace = OpenWorkspace::new(root, Document::from_value(document)?);
        let (workspaces, slot) = paths(&dirs)?;
        let places =
            Places::for_document(&workspaces, &slot, &workspace.root, &workspace.document)?;
        resume_pair(&workspace, &places, dir)
    })
    .await
}

/// Whose card the mounted `card` is (the workspace and its base image), or none when it is no mount of this app: a page that restarted
/// while the native side kept its boot asks this to take the card over.
#[tauri::command]
pub(crate) async fn workspace_card_owner(
    app: AppHandle,
    card: PathBuf,
) -> Result<Option<CardOwner>, String> {
    let Some(dir) = card.parent() else {
        return Ok(None);
    };
    let mounted = app
        .state::<Mounts>()
        .0
        .lock()
        .map_err(problem)?
        .iter()
        .any(|held| held.path() == dir);
    Ok(mounted.then(|| CardOwner::read(dir)).flatten())
}

#[cfg(test)]
mod tests;
