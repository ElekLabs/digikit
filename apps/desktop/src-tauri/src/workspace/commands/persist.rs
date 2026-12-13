use super::super::{
    bundle::WorkingCard,
    document::Document,
    location::Location,
    save::{Save, save},
    save_as::{SaveAs, save_as},
    working,
    written::Written,
};
use super::{blocking::run, places::paths, tracked::Tracked};
use crate::state_dirs::StateDirs;
use digi_control::cards::PRIVATE_CARD_MARKER;
use std::path::PathBuf;
use tauri::State;

/// Persist the page's document: into the workspace folder (or the slot) or into its working folder (`target`), with a capture of the working
/// card (`capture`: none, the overlay, or the overlay and the running state; a pause of one to three seconds, and a runtime that cannot be
/// saved is saved as a card alone). The document is checked as a document read from a folder is. The answer is what was written: the
/// emulator section with the card's own fields (checkpoint, running state, image pin).
#[tauri::command]
pub(crate) async fn workspace_persist(
    host: State<'_, crate::Host>,
    dirs: State<'_, StateDirs>,
    input: Save,
) -> Result<Written, String> {
    let handle = host.handle.clone();
    let dirs = dirs.inner().clone();
    run(move || {
        let (workspaces, slot) = paths(&dirs)?;
        save(&handle, &workspaces, &slot, input, None)
    })
    .await
}

/// Save As and the new workspace of a document: the page's document (under a new id) written as a new folder that must not exist. The blobs
/// come from the capture, and from the workspace it copies (its working folder and its folder).
#[tauri::command]
pub(crate) async fn workspace_save_as(
    host: State<'_, crate::Host>,
    dirs: State<'_, StateDirs>,
    input: SaveAs,
) -> Result<Written, String> {
    let handle = host.handle.clone();
    let dirs = dirs.inner().clone();
    run(move || {
        let (workspaces, slot) = paths(&dirs)?;
        save_as(&handle, &workspaces, &slot, input)
    })
    .await
}

#[tauri::command]
pub(crate) async fn workspace_preserve(
    host: State<'_, crate::Host>,
    card: PathBuf,
) -> Result<(), String> {
    let handle = host.handle.clone();
    run(move || {
        let dir = card.parent().ok_or("no working card folder")?;
        if !dir.join(PRIVATE_CARD_MARKER).is_file() {
            return Err("not a workspace mount".into());
        }
        let bytes = handle.read(&card)?.into_bytes();
        crate::workspace::blob::atomic(dir, "overlay.bin", &bytes)?;
        crate::workspace::blob::atomic(dir, PRIVATE_CARD_MARKER, b"used")
    })
    .await
}

/// The working folder's document of the workspace `id` (the page takes it as its live document, marked changed).
#[tauri::command]
pub(crate) async fn workspace_read_working(
    dirs: State<'_, StateDirs>,
    id: String,
) -> Result<Document, String> {
    let dirs = dirs.inner().clone();
    run(move || Location::working(&paths(&dirs)?.0, &id)?.read_document()).await
}

/// Delete the working folder of the workspace `id` (none is not an error), and stop the quit from keeping its tracked document.
#[tauri::command]
pub(crate) async fn workspace_discard_working(
    dirs: State<'_, StateDirs>,
    tracked: State<'_, Tracked>,
    id: String,
) -> Result<(), String> {
    let dirs = dirs.inner().clone();
    // first: a quit after this must not write the document again
    tracked.forget(&id)?;
    run(move || working::discard(&Location::working(&paths(&dirs)?.0, &id)?)).await
}
