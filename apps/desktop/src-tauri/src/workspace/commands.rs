//! Desktop dialog and controller adapters for workspaces: the Tauri commands. Each is one step of a contract (docs/design/workspace-persistence.md):
//! open and the read of a working document answer a document; `persist` and Save As answer what they wrote; the rest move blobs or keep
//! a value in memory.
use super::{
    add_emulator::add_emulator,
    bundle::{Followed, OpenWorkspace, WorkingCard, digest, open_at, read, refollow},
    create::{Create, create, create_hardware},
    document::{Document, Emulator, MANIFEST, problem},
    dsp,
    export_card::{card_files, export_card},
    location::Location,
    mount::{CardOwner, Mount, Mounted, ResumePair, mount, resume_pair},
    replace_card::{Replacement, replace_card},
    resume::QUIT_PATIENCE,
    save::{Save, quit_save, save},
    save_as::{SaveAs, save_as},
    settle::settle,
    unsaved::{Unsaved, create_unsaved, create_unsaved_hardware, open_slot, reset_slot},
    working::{self, Places},
    written::Written,
};
use crate::state_dirs::StateDirs;
use digi_control::{Handle, cards::PRIVATE_CARD_MARKER, firmware::sha256_hex};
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

/// The page's latest document and where it is (the folder or the slot), kept in memory for the quit: when the page cannot answer, the app
/// writes this to the working folder. The page sends every new document.
#[derive(Default)]
pub(crate) struct Tracked(Mutex<Option<(Document, PathBuf)>>);

impl Tracked {
    /// Hold `document` (at `root`), or nothing.
    fn hold(&self, held: Option<(Document, PathBuf)>) -> Result<(), String> {
        *self.0.lock().map_err(problem)? = held;
        Ok(())
    }

    /// Forget the document when it is the workspace `id`: its working folder was just discarded, and a quit must not recreate it.
    fn forget(&self, id: &str) -> Result<(), String> {
        let mut held = self.0.lock().map_err(problem)?;
        if held
            .as_ref()
            .is_some_and(|(document, _)| document.id() == id)
        {
            *held = None;
        }
        Ok(())
    }

    /// The quit with no answer from the page: the tracked document and the working card's overlay (no running state: nothing waits for a
    /// pause) go to the working folder, or the slot, within the quit's deadline. A saved workspace whose document is as saved has nothing
    /// to keep.
    pub(crate) fn checkpoint(&self, host: &crate::Host, dirs: &StateDirs) {
        let Some((document, root)) = self.0.lock().ok().and_then(|t| t.clone()) else {
            return;
        };
        let run = || -> Result<(), String> {
            let (workspaces, slot) = paths(dirs)?;
            let card = host.handle.path().ok();
            quit_save(
                &host.handle,
                &workspaces,
                &slot,
                root,
                document,
                card,
                QUIT_PATIENCE,
            )
            .map(drop)
        };
        if let Err(error) = run() {
            log::error!(target: "workspace", "could not keep the workspace at quit: {error}");
        }
    }
}

/// The app's workspaces folder and the unsaved slot in it (neither need exist yet, the folder is created).
fn paths(dirs: &StateDirs) -> Result<(PathBuf, PathBuf), String> {
    let parent = dirs.workspaces();
    fs::create_dir_all(&parent).map_err(problem)?;
    let parent = parent.canonicalize().map_err(problem)?;
    let slot = parent.join("unsaved");
    Ok((parent, slot))
}

fn slot_dir(dirs: &StateDirs) -> Result<PathBuf, String> {
    Ok(paths(dirs)?.1)
}

/// The saved and working places of the workspace in `root`.
fn places(dirs: &StateDirs, root: &std::path::Path) -> Result<Places, String> {
    let (workspaces, slot) = paths(dirs)?;
    Places::of(&workspaces, &slot, root)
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
        "export" => {
            let name = name
                .unwrap_or_else(|| "Card".into())
                .replace(['/', '\\', ':'], "-");
            run(move || {
                Ok(dialog
                    .set_title("Export card image")
                    .add_filter("Card image", &["img"])
                    .set_file_name(name)
                    .blocking_save_file())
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
    input: Create,
) -> Result<OpenWorkspace, String> {
    let handle = host.handle.clone();
    run(move || create(&handle, input)).await
}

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

/// Keep the page's latest document and its location in memory for the quit (none: nothing is open). Nothing is written.
#[tauri::command]
pub(crate) async fn workspace_track(
    tracked: State<'_, Tracked>,
    document: Option<Value>,
    root: Option<PathBuf>,
) -> Result<(), String> {
    let held = match (document, root) {
        (Some(document), Some(root)) => Some((Document::from_value(document)?, root)),
        _ => None,
    };
    tracked.hold(held)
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

#[cfg(test)]
mod tests {
    use super::{MountFailure, Tracked};
    use crate::workspace::bundle::tests::document;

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

    #[test]
    fn discarding_a_workspace_drops_its_tracked_document_and_only_its_own() {
        let tracked = Tracked::default();
        tracked.hold(Some((document(), "/folder".into()))).unwrap();
        tracked.forget("another").unwrap();
        assert!(tracked.0.lock().unwrap().is_some());
        tracked.forget("fixture").unwrap();
        assert!(tracked.0.lock().unwrap().is_none());
    }
}
