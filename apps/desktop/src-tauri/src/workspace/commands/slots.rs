use super::super::{
    bundle::{Followed, OpenWorkspace, refollow},
    create::create_hardware,
    prepared::drive_selection,
    unsaved::{Unsaved, create_unsaved, create_unsaved_hardware, open_slot, reset_slot},
};
use super::{blocking::run, places::paths};
use crate::state_dirs::StateDirs;
use digi_control::Handle;
use std::path::PathBuf;
use tauri::State;

fn slot_dir(dirs: &StateDirs) -> Result<PathBuf, String> {
    Ok(paths(dirs)?.1)
}

#[tauri::command]
pub(crate) async fn workspace_slot_root(dirs: State<'_, StateDirs>) -> Result<PathBuf, String> {
    let dirs = dirs.inner().clone();
    run(move || slot_dir(&dirs)).await
}

/// Replace the unsaved slot with a new workspace built from the firmware and the card (the device's folder, else an empty card, for none).
#[tauri::command]
pub(crate) async fn workspace_create_unsaved(
    host: State<'_, crate::Host>,
    dirs: State<'_, StateDirs>,
    mut input: Unsaved,
) -> Result<OpenWorkspace, String> {
    let handle: Handle = host.handle.clone();
    let dirs = dirs.inner().clone();
    run(move || {
        input.prepare(&dirs.library(), crate::firmware::package_bytes)?;
        create_unsaved(&handle, &slot_dir(&dirs)?, input)
    })
    .await
}

/// The store paths the device's +Drive folder selects: what a card prepared from it keeps ahead of the plan's modules.
#[tauri::command]
pub(crate) async fn workspace_drive_selection(
    host: State<'_, crate::Host>,
    device: String,
) -> Result<Vec<String>, String> {
    let handle: Handle = host.handle.clone();
    run(move || drive_selection(&handle, &device)).await
}

/// A workspace for a device alone (no card, no checkpoint) in the new folder `root`.
#[tauri::command]
pub(crate) async fn workspace_create_hardware(
    root: PathBuf,
    name: String,
    device: String,
    port: String,
) -> Result<OpenWorkspace, String> {
    run(move || create_hardware(&root, &name, &device, &port)).await
}

/// Open the unsaved slot: what it holds, or a new empty workspace when it holds none (the app always has a workspace open).
#[tauri::command]
pub(crate) async fn workspace_open_slot(
    dirs: State<'_, StateDirs>,
) -> Result<OpenWorkspace, String> {
    let dirs = dirs.inner().clone();
    run(move || open_slot(&slot_dir(&dirs)?)).await
}

/// Replace the unsaved slot with a new empty workspace (Close of the slot).
#[tauri::command]
pub(crate) async fn workspace_reset_slot(
    dirs: State<'_, StateDirs>,
) -> Result<OpenWorkspace, String> {
    let dirs = dirs.inner().clone();
    run(move || reset_slot(&slot_dir(&dirs)?)).await
}

/// Replace the unsaved slot with a hardware-only workspace.
#[tauri::command]
pub(crate) async fn workspace_create_unsaved_hardware(
    dirs: State<'_, StateDirs>,
    device: String,
    port: String,
) -> Result<OpenWorkspace, String> {
    let dirs = dirs.inner().clone();
    run(move || create_unsaved_hardware(&slot_dir(&dirs)?, &device, &port)).await
}

/// The unsaved workspace follows its firmware file: what the file is now (the page's document takes it).
#[tauri::command]
pub(crate) async fn workspace_refollow(root: PathBuf) -> Result<Followed, String> {
    run(move || refollow(&root)).await
}
