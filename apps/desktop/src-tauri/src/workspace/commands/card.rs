use super::super::{
    add_emulator::add_emulator,
    bundle::digest,
    bundle::read,
    document::{Document, Emulator, problem},
    dsp,
    export_card::{card_files, export_card},
    replace_card::{Replacement, replace_card},
    working::Places,
};
use super::{
    blocking::run,
    places::{paths, places},
};
use crate::state_dirs::StateDirs;
use serde_json::Value;
use std::path::PathBuf;
use tauri::{AppHandle, State};

/// Show the workspace's firmware file in the system's file manager. The path comes from the workspace document, not from the page.
#[tauri::command]
pub(crate) async fn workspace_reveal_firmware(app: AppHandle, root: PathBuf) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let file = run(move || {
        let path = read(&root)?
            .document
            .emulator()?
            .firmware()
            .path()
            .to_path_buf();
        // the file manager takes a plain path: the document may hold a `\\?\` one (what `canonicalize` returns on Windows)
        let path = dunce::simplified(&path).to_path_buf();
        if !path.exists() {
            return Err("Firmware file not found.".into());
        }
        Ok(path)
    })
    .await?;
    app.opener().reveal_item_in_dir(file).map_err(problem)
}

/// Show the card image of the workspace's document in the system's file manager. The path comes from the document, not from the page.
#[tauri::command]
pub(crate) async fn workspace_reveal_card(
    app: AppHandle,
    dirs: State<'_, StateDirs>,
    root: PathBuf,
    document: Value,
) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dirs = dirs.inner().clone();
    let file = run(move || {
        let document = Document::from_value(document)?;
        let (workspaces, slot) = paths(&dirs)?;
        let places = Places::for_document(&workspaces, &slot, &root, &document)?;
        let (base, _) = card_files(&places, &document)?;
        // the file manager takes a plain path
        Ok(dunce::simplified(&base).to_path_buf())
    })
    .await?;
    app.opener().reveal_item_in_dir(file).map_err(problem)
}

/// Write the card of `document` (its base image and overlay, as the places hold them) to the file `destination`, as one image.
#[tauri::command]
pub(crate) async fn workspace_export_card(
    dirs: State<'_, StateDirs>,
    root: PathBuf,
    document: Value,
    destination: PathBuf,
) -> Result<(), String> {
    let dirs = dirs.inner().clone();
    run(move || {
        let document = Document::from_value(document)?;
        let (workspaces, slot) = paths(&dirs)?;
        let places = Places::for_document(&workspaces, &slot, &root, &document)?;
        let (base, overlay) = card_files(&places, &document)?;
        export_card(&base, overlay.as_deref(), &destination)
    })
    .await
}

/// Build a new card for the open workspace from a card image or a folder (`kind`) as a blob in its working folder and return its emulator
/// section; the page takes the card from it as an edit and drops the checkpoint.
#[tauri::command]
pub(crate) async fn workspace_replace_card(
    dirs: State<'_, StateDirs>,
    root: PathBuf,
    firmware: PathBuf,
    runtime: bool,
    dsp: bool,
    kind: String,
    input: PathBuf,
) -> Result<Emulator, String> {
    let dirs = dirs.inner().clone();
    run(move || {
        let places = places(&dirs, &root)?;
        replace_card(
            &places.working,
            firmware,
            runtime,
            dsp,
            Replacement::parse(&kind)?,
            &input,
        )
    })
    .await
}

/// Build the card of the emulator for the open workspace (a hardware workspace has none) as a blob in its working folder and return the
/// device model and the emulator section; the page puts it into its document, and Save copies the card into the folder.
#[tauri::command]
pub(crate) async fn workspace_add_emulator(
    host: State<'_, crate::Host>,
    dirs: State<'_, StateDirs>,
    root: PathBuf,
    firmware: PathBuf,
    runtime: bool,
    dsp: bool,
) -> Result<Value, String> {
    let handle = host.handle.clone();
    let dirs = dirs.inner().clone();
    run(move || {
        let places = places(&dirs, &root)?;
        let (device, emulator) = add_emulator(
            &handle,
            &places.saved,
            &places.working,
            firmware,
            runtime,
            dsp,
        )?;
        Ok(serde_json::json!({ "device": device, "emulator": emulator }))
    })
    .await
}

/// The digest of the live card's state; a checkpoint of it is named by it.
#[tauri::command]
pub(crate) async fn workspace_card_digest(
    host: State<'_, crate::Host>,
    card: PathBuf,
) -> Result<String, String> {
    let handle = host.handle.clone();
    run(move || digest(&handle, &card)).await
}

/// Copy a DSP report folder into the workspace's working folder and return its name there (`dsp/<digest>`); Save copies it into the folder.
#[tauri::command]
pub(crate) async fn workspace_copy_dsp_report(
    dirs: State<'_, StateDirs>,
    root: PathBuf,
    module: String,
    source: dsp::ReportSource,
) -> Result<String, String> {
    let dirs = dirs.inner().clone();
    run(move || {
        let working = places(&dirs, &root)?.working;
        working.create()?;
        dsp::copy(working.root(), &module, &source)
    })
    .await
}
