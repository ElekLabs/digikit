//! Desktop dialog and controller adapters for workspace bundles.
use super::{
    add_emulator::add_emulator,
    bundle::{
        Create, Followed, OpenWorkspace, WorkingCard, attach, create, create_hardware, digest,
        mount, open, read, refollow, save_document, save_resumable,
    },
    document::{
        Attachment, Document, Emulator, LEGACY_MANIFEST, MANIFEST, TargetKind, asset, atomic,
        problem,
    },
    dsp, recovery,
    resume::{QUIT_PATIENCE, SAVE_PATIENCE},
    unsaved::{Unsaved, create_unsaved, create_unsaved_hardware},
};
use crate::state_dirs::StateDirs;
use digi_control::Handle;
use digi_control::{cards::PRIVATE_CARD_MARKER, firmware::sha256_hex};
use serde_json::Value;
use std::{fs, path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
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

/// The mounted card of the unsaved slot, checkpointed when the app quits.
#[derive(Default)]
pub(crate) struct Tracked(Mutex<Option<(PathBuf, PathBuf)>>);

impl Tracked {
    pub(crate) fn checkpoint(&self, host: &crate::Host) {
        let Some((root, card)) = self.0.lock().ok().and_then(|t| t.clone()) else {
            return;
        };
        // the running state goes with the card, but the app waits for it only so long
        if let Err(error) =
            save_resumable(&host.handle, &root, Some(&card), "", Some(QUIT_PATIENCE))
        {
            eprintln!("workspace: could not checkpoint the unsaved workspace: {error}");
        }
    }
}

fn slot_dir(dirs: &StateDirs) -> Result<PathBuf, String> {
    let parent = dirs.workspaces();
    fs::create_dir_all(&parent).map_err(problem)?;
    Ok(parent.canonicalize().map_err(problem)?.join("unsaved"))
}

async fn run<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(problem)?
}

#[tauri::command]
pub(crate) async fn workspace_pick(
    app: AppHandle,
    kind: String,
    name: Option<String>,
) -> Result<Option<PathBuf>, String> {
    let dialog = app.dialog().file();
    let pick = match kind.as_str() {
        "open" => {
            run(move || {
                Ok(dialog
                    .set_title("Open Workbench workspace.json")
                    .add_filter("Workspace", &["json"])
                    .blocking_pick_file())
            })
            .await?
        }
        "image" => {
            run(move || {
                Ok(dialog
                    .set_title("Choose card image")
                    .add_filter("Card image", &["img"])
                    .blocking_pick_file())
            })
            .await?
        }
        "folder" => {
            run(move || {
                Ok(dialog
                    .set_title("Choose +Drive folder")
                    .blocking_pick_folder())
            })
            .await?
        }
        "attachment" => {
            run(move || {
                Ok(dialog
                    .set_title("Attach a capture, WAV or comparison")
                    .add_filter("Capture, WAV or comparison", &["json", "wav"])
                    .blocking_pick_file())
            })
            .await?
        }
        "save" => {
            let name = name
                .unwrap_or_else(|| "Untitled Workspace".into())
                .replace(['/', '\\', ':'], "-");
            let mut dialog = dialog
                .set_title("Create workspace folder")
                .set_file_name(name);
            if let Ok(music) = app.path().audio_dir() {
                // the folder of the older name keeps being the start folder until the new one exists
                let dir = music.join("Digikit Workspaces");
                let dir = if !dir.exists() && music.join("Digikit Sessions").is_dir() {
                    music.join("Digikit Sessions")
                } else {
                    dir
                };
                if fs::create_dir_all(&dir).is_ok() {
                    dialog = dialog.set_directory(dir);
                }
            }
            run(move || Ok(dialog.blocking_save_file())).await?
        }
        _ => return Err("unknown workspace picker".into()),
    };
    pick.map(|p| p.into_path().map_err(problem)).transpose()
}

#[tauri::command]
pub(crate) async fn workspace_open(file: PathBuf) -> Result<OpenWorkspace, String> {
    run(move || {
        let root = if file.is_dir() {
            &file
        } else if file
            .file_name()
            .is_some_and(|n| n == MANIFEST || n == LEGACY_MANIFEST)
        {
            file.parent()
                .ok_or("the workspace file needs a parent folder")?
        } else {
            return Err(
                "select workspace.json to open a workspace, or use Open capture for a recording"
                    .into(),
            );
        };
        open(root)
    })
    .await
}

#[tauri::command]
pub(crate) async fn workspace_create(
    host: State<'_, crate::Host>,
    input: Create,
) -> Result<OpenWorkspace, String> {
    let handle = host.handle.clone();
    run(move || create(&handle, input)).await
}

/// Mount the working card of the workspace in `root` for the page's `document` (its firmware pin, checkpoint and saved running state decide
/// the card; it need not be saved). The answer holds the document with the firmware's place when it moved (Locate firmware); nothing is
/// written to the folder.
#[tauri::command]
pub(crate) async fn workspace_mount(
    app: AppHandle,
    root: PathBuf,
    document: Value,
    firmware: Option<PathBuf>,
) -> Result<(OpenWorkspace, PathBuf), MountFailure> {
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
        if path != pinned.path() {
            let moved = dunce::canonicalize(&path).map_err(|e| MountFailure::other(problem(e)))?;
            doc.emulator_mut()
                .map_err(|e| MountFailure::other(e.to_string()))?
                .firmware_mut()
                .set_path(moved);
        }
        let (dir, image) = mount(&workspace).map_err(MountFailure::other)?;
        app.state::<Mounts>()
            .0
            .lock()
            .map_err(|e| MountFailure::other(problem(e)))?
            .push(dir);
        Ok((workspace, image))
    })
    .await
    .map_err(|e| MountFailure::other(problem(e)))?
}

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

/// Build the card of the emulator for the open workspace (a hardware workspace has none) into its folder and return the emulator section;
/// the page puts it into its document.
#[tauri::command]
pub(crate) async fn workspace_add_emulator(
    host: State<'_, crate::Host>,
    root: PathBuf,
    firmware: PathBuf,
    runtime: bool,
    dsp: bool,
) -> Result<Emulator, String> {
    let handle = host.handle.clone();
    run(move || add_emulator(&handle, &root, firmware, runtime, dsp)).await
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

/// Save the page's document as the workspace in `root`: the card's checkpoint first (with `card`; with `resume` also the running state), then
/// the document, atomically. The document is checked as a document read from a folder is. The answer is what was written: the card's
/// fields (checkpoint, resume, image pin) are the save's.
#[tauri::command]
pub(crate) async fn workspace_save(
    host: State<'_, crate::Host>,
    root: PathBuf,
    card: Option<PathBuf>,
    document: Value,
    resume: Option<bool>,
) -> Result<OpenWorkspace, String> {
    let handle = host.handle.clone();
    let bound = resume.unwrap_or(false).then_some(SAVE_PATIENCE);
    run(move || {
        save_document(
            &handle,
            &root,
            Document::from_value(document)?,
            card.as_deref(),
            bound,
        )
    })
    .await
}

/// Copy a DSP report folder into the workspace folder and return its name there (`dsp/<digest>`).
#[tauri::command]
pub(crate) async fn workspace_copy_dsp_report(
    root: PathBuf,
    module: String,
    source: dsp::ReportSource,
) -> Result<String, String> {
    run(move || dsp::copy(&root, &module, &source)).await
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
        atomic(dir, "overlay.bin", &bytes)?;
        atomic(dir, PRIVATE_CARD_MARKER, b"used")
    })
    .await
}

#[tauri::command]
pub(crate) async fn workspace_attach(
    root: PathBuf,
    source: PathBuf,
    target: Option<TargetKind>,
) -> Result<Attachment, String> {
    run(move || attach(root, source, target)).await
}

#[tauri::command]
pub(crate) async fn workspace_read_capture(root: PathBuf, path: String) -> Result<String, String> {
    run(move || {
        // the document may hold the entry only in the page (not saved yet): the file's place and name decide
        if !path.starts_with("attachments/") || !path.ends_with(".capture.json") {
            return Err("not a capture attached to this workspace".into());
        }
        let root = root.canonicalize().map_err(problem)?;
        fs::read_to_string(asset(&root, &path)?).map_err(problem)
    })
    .await
}

#[tauri::command]
pub(crate) async fn workspace_open_attachment(
    app: AppHandle,
    root: PathBuf,
    path: String,
) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let file = run(move || {
        if !path.starts_with("attachments/")
            || !(path.ends_with(".wav") || path.ends_with(".json"))
            || path.ends_with(".capture.json")
        {
            return Err("not an audio artifact attached to this workspace".into());
        }
        asset(&root.canonicalize().map_err(problem)?, &path)
    })
    .await?;
    app.opener()
        .open_path(file.display().to_string(), None::<&str>)
        .map_err(problem)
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
    input: Unsaved,
) -> Result<OpenWorkspace, String> {
    let handle: Handle = host.handle.clone();
    let dirs = dirs.inner().clone();
    run(move || create_unsaved(&handle, &slot_dir(&dirs)?, input)).await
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

#[tauri::command]
pub(crate) async fn workspace_track(
    tracked: State<'_, Tracked>,
    root: Option<PathBuf>,
    card: Option<PathBuf>,
) -> Result<(), String> {
    *tracked.0.lock().map_err(problem)? = root.zip(card);
    Ok(())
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

fn recovery_dir(dirs: &StateDirs, id: &str) -> Result<PathBuf, String> {
    recovery::folder(&dirs.workspaces(), id)
}

/// Write the recovery copy of the saved workspace `document` (and with `card`, the card's overlay as it is now). The saved folder is not
/// touched.
#[tauri::command]
pub(crate) async fn workspace_save_recovery(
    host: State<'_, crate::Host>,
    dirs: State<'_, StateDirs>,
    card: Option<PathBuf>,
    document: Value,
) -> Result<Document, String> {
    let handle = host.handle.clone();
    let dirs = dirs.inner().clone();
    run(move || {
        let document = Document::from_value(document)?;
        let folder = recovery_dir(&dirs, document.id())?;
        fs::create_dir_all(folder.join("card")).map_err(problem)?;
        Ok(save_document(&handle, &folder, document, card.as_deref(), None)?.document)
    })
    .await
}

/// The recovery copy of the workspace `id` saved in `root`, if there is one.
#[tauri::command]
pub(crate) async fn workspace_find_recovery(
    dirs: State<'_, StateDirs>,
    root: PathBuf,
    id: String,
) -> Result<Option<recovery::Recovery>, String> {
    let dirs = dirs.inner().clone();
    run(move || Ok(recovery::find(&recovery_dir(&dirs, &id)?, &root))).await
}

/// Bring the recovery copy's card files into the workspace folder and return its document (the page takes it as its edits).
#[tauri::command]
pub(crate) async fn workspace_restore_recovery(
    dirs: State<'_, StateDirs>,
    root: PathBuf,
    id: String,
) -> Result<Document, String> {
    let dirs = dirs.inner().clone();
    run(move || recovery::restore(&recovery_dir(&dirs, &id)?, &root)).await
}

#[tauri::command]
pub(crate) async fn workspace_discard_recovery(
    dirs: State<'_, StateDirs>,
    id: String,
) -> Result<(), String> {
    let dirs = dirs.inner().clone();
    run(move || recovery::discard(&recovery_dir(&dirs, &id)?)).await
}

#[cfg(test)]
mod tests {
    use super::MountFailure;

    /// The wire shape of a refused mount, shared with the page's parse test.
    #[test]
    fn a_mount_failure_serializes_as_kind_and_message() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../ui/tests/fixtures/mount-failures.json"
        ))
        .unwrap();
        assert_eq!(
            serde_json::to_value(MountFailure::firmware_missing()).unwrap(),
            fixture["firmware-missing"]
        );
        assert_eq!(
            serde_json::to_value(MountFailure::other("not this firmware")).unwrap(),
            fixture["other"]
        );
    }
}
