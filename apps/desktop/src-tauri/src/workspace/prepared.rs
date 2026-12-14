//! The plan of a card prepared before its first boot, as the page hands it over: the store paths of the system package, the services, the port
//! file and the modules, where the host reads each, and the selection. The page works the plan out (`workbench-core` `planCard`); no bytes cross the
//! IPC. The host reads the files from its own store and gives the card build their bytes as additions to the folder it builds from.
use digi_control::cards::CardAdditions;
use plusdrive_format::StoreFile;
use plusdrive_format::{SELECTION_FILE, parse_selection_txt};
use serde::Deserialize;
use std::path::Path;

use super::{bundle::WorkingCard, store_path::inside_store};
use crate::library;

/// Where the host reads a store file.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum ReadFrom {
    /// The checkout's built system package.
    Package,
    /// A file of the device's folder of the module library (`library::read` keeps the read inside it).
    Library { device: String, file: String },
}

#[derive(Deserialize)]
struct PreparedFile {
    /// The store path the file has on the card.
    path: String,
    from: ReadFrom,
}

/// The files a new card is prepared with and its selection.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Prepared {
    files: Vec<PreparedFile>,
    /// The whole selection of the card: the folder's own entries and the plan's modules after them (`planCard` merges). Empty: the folder's stays.
    selection: Vec<String>,
    /// The plan holds what the after-boot install would put on the card: the new workspace records the card as set up.
    #[serde(default)]
    set_up: bool,
}

impl Prepared {
    /// Whether the card the plan prepares needs no install after its boot.
    pub(super) fn set_up(&self) -> bool {
        self.set_up
    }

    /// The additions these make to a card: each file read from the host's store (`package` is asked only when a file is the system package).
    pub(super) fn read(
        &self,
        library: &Path,
        package: impl FnOnce() -> Result<Vec<u8>, String>,
    ) -> Result<CardAdditions, String> {
        let mut package = Some(package);
        let mut store = Vec::with_capacity(self.files.len());
        for file in &self.files {
            let path = inside_store(&file.path)?.to_string();
            let bytes = match &file.from {
                ReadFrom::Package => package.take().ok_or("the system package is named twice")?()?,
                ReadFrom::Library { device, file } => library::read(library, device, file)?,
            };
            store.push(StoreFile {
                path,
                bytes,
                dir: false,
            });
        }
        let selection = self
            .selection
            .iter()
            .map(|path| inside_store(path).map(str::to_string))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(CardAdditions {
            store,
            selection: (!selection.is_empty()).then_some(selection),
        })
    }
}

/// The selection of the device's +Drive folder (the card a new workspace starts from): its `digikit/selection.txt`, none when the device has no folder
/// or the folder selects nothing. The page merges the plan's modules into it, so the card build can take the result whole.
pub(crate) fn drive_selection(
    working: &impl WorkingCard,
    device: &str,
) -> Result<Vec<String>, String> {
    let Some(folder) = working.device_folder(device)? else {
        return Ok(Vec::new());
    };
    folder_selection(&folder)
}

fn folder_selection(folder: &Path) -> Result<Vec<String>, String> {
    match std::fs::read_to_string(folder.join("digikit").join(SELECTION_FILE)) {
        Ok(text) => parse_selection_txt(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests;
