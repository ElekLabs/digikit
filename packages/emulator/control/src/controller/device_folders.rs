//! The +Drive folder a card was built from, and the text of a path in a message.

use super::*;

/// Where the loaded card came from and whether a quit writes the firmware's changes back to it.
pub(super) struct CardFolder {
    pub(super) image: PathBuf,
    pub(super) dir: PathBuf,
    pub(super) sync: bool,
    /// Where exports and backups go (`card.load {export_out}`); default `$DIGI_PLUSDRIVE_OUT` or `out/plusdrive`.
    pub(super) out: Option<PathBuf>,
}

/// A path as shown in a log line: relative to the working directory when it is below it.
pub(super) fn display_path(path: &Path) -> String {
    std::env::current_dir()
        .ok()
        .and_then(|cwd| path.strip_prefix(cwd).ok().map(|p| p.display().to_string()))
        .unwrap_or_else(|| path.display().to_string())
}

impl Controller {
    pub(super) fn card_synced(&self, image: Option<&Path>) -> bool {
        let Some(image) = image else {
            return false;
        };
        if let Some(used) = cards::private_card(image) {
            return used;
        }
        self.card_folder
            .as_ref()
            .is_some_and(|f| f.sync && f.image == image)
            || self.startup_card_folder.as_ref().is_some_and(|s| s.sync)
            || (self.folder_state.sync() && self.folder_state.next_auto_is(image))
    }

    /// The first load that mounts a card image takes the startup `--card-folder`: that card's +Drive folder.
    pub(super) fn adopt_card_folder(&mut self, card: Option<&PathBuf>) {
        // A card `default_card` built from the device's folder: that folder is its +Drive folder.
        self.folder_state.clear_auto_card();
        if card.is_some_and(|image| cards::private_card(image).is_some()) {
            self.card_folder = None;
            return;
        }
        if let Some((image, dir)) = self.folder_state.take_next_auto()
            && card == Some(&image)
        {
            self.card_folder = Some(CardFolder {
                image: image.clone(),
                dir: dir.clone(),
                sync: self.folder_state.sync(),
                out: None,
            });
            self.folder_state.set_auto_card(image, dir);
            return;
        }
        let (Some(card), Some(source)) = (card, self.startup_card_folder.take()) else {
            return;
        };
        eprintln!(
            "card: {} is the +Drive folder of this card; {}",
            display_path(&source.dir),
            if source.sync {
                "the firmware's changes are exported to it on exit"
            } else {
                "exit does not export (card.export does)"
            }
        );
        self.card_folder = Some(CardFolder {
            image: card.clone(),
            dir: source.dir,
            sync: source.sync,
            out: source.out,
        });
    }

    /// The card of an image loaded without a `card` parameter, first match:
    /// 1. the running card of the same device when the user chose it (samples picked in the app): it stays;
    /// 2. a card built from the device's folder (`plus_drive/<device>/` or the user's choice) when the folder holds something the
    ///    device's card takes: built again from the folder as it is now (cached by content), so a new folder applies at a load;
    /// 3. a DT2 image: the running DT2's card. An image of another device never gets the DT2's card (opening a DN2 file in a DT2
    ///    session must not mount it).
    /// `stock` is the unpatched image when `bytes` is a patched one: the card belongs to the stock firmware.
    pub(super) fn default_card(&mut self, bytes: &[u8], stock: Option<&[u8]>) -> Option<PathBuf> {
        self.folder_state.clear_next_auto();
        let device = runtime_patch::device_short(bytes)?;
        let running = self
            .engine
            .loaded
            .as_ref()
            .filter(|l| runtime_patch::device_short(&l.current) == Some(device))
            .and_then(|l| l.card.clone());
        let own = self.folder_state.auto_card_image();
        if let Some(card) = running.as_ref().filter(|card| Some(*card) != own) {
            return Some(card.clone());
        }
        if let Some(card) =
            self.card_from_device_folder(device, stock.unwrap_or(bytes), stock.is_some())
        {
            return Some(card);
        }
        if device != "dt2" {
            return None;
        }
        running
    }

    /// The folder a card of `device` is built from, with the files it takes: the device's folder (the user's choice, the launcher's,
    /// else `plus_drive/<device>/`) when it exists and holds something the device's card takes.
    fn device_card_folder(&self, device: &str) -> Option<(PathBuf, Vec<String>)> {
        if !self.folder_state.device_cards() {
            return None;
        }
        let dir = self
            .folder_state
            .folders()
            .folder(device)
            .filter(|d| d.is_dir())?;
        let files = cards::device_files(device, &dir)
            .ok()
            .filter(|f| !f.is_empty())?;
        Some((dir, files))
    }

    /// `card.device_folder {device}`: `{folder}`, the folder a load of `device` builds its card from (null: none). A host that builds
    /// a card of its own (the desktop's new workspace) seeds it from the same folder.
    pub(super) fn rpc_card_device_folder(&self, p: &Params) -> RpcResult {
        let device = p.str("device")?;
        if !device_ok(device) {
            return Err(RpcError::bad_params(format!(
                "not a device name: {device:?}"
            )));
        }
        Ok(
            json!({"folder": self.device_card_folder(device).map(|(dir, _)| dir.display().to_string())}),
        )
    }

    /// Build (or reuse) the card of `device`'s folder. A folder with nothing for the card, or a build that fails, gives no card (the
    /// load goes on without it); the failure is printed.
    fn card_from_device_folder(
        &mut self,
        device: &str,
        syx: &[u8],
        stock: bool,
    ) -> Option<PathBuf> {
        let (dir, files) = self.device_card_folder(device)?;
        // The card belongs to the stock firmware: a patched image that was not patched here names its base in its patch record.
        let found;
        let syx = if stock {
            syx
        } else {
            let mut image = Loaded::stock(syx.to_vec(), None);
            let _ = image.find_base();
            found = image.base.unwrap_or_default();
            &found
        };
        match cards::ensure_card(device, &self.run_dir, syx, &dir, &files, |_, _| {}) {
            Ok((paths, cached, _)) => {
                eprintln!(
                    "card: {} {} from {} ({} files)",
                    if cached { "reusing" } else { "built" },
                    display_path(&paths.image),
                    display_path(&dir),
                    files.len()
                );
                self.folder_state.set_next_auto(paths.image.clone(), dir);
                Some(paths.image)
            }
            Err(error) => {
                eprintln!("card: no card from {}: {error}", display_path(&dir));
                None
            }
        }
    }

    /// `card.folder`: the module store's folder: its path, the files under `digikit/` with size and file hash, the time of the last pass
    /// (ms since the epoch) and what it did, and whether the card has writes the folder does not hold yet. And the folder's place in
    /// the device's choice: `device`, `default_folder`, `custom` (the user chose the folder), `chosen_missing` (a saved choice whose
    /// folder is gone: the default is used), `next_folder` (what the next load uses) and `reload_needed` (it is not `folder`: a device
    /// with a path filesystem takes the new folder when its card is built again, at the next load). `overlay`: the loaded card has a saved
    /// `overlay.bin` (`card.reset_overlay` can set it aside).
    pub(super) fn rpc_card_folder(&mut self) -> RpcResult {
        let mut status = match self.folder_state.mirror() {
            Some(m) => m.status(plusdrive_format::mirror::folder_files(&m.dir)),
            None => {
                json!({"folder": null, "continuous": false, "files": [], "last_sync": null, "error": null})
            }
        };
        status["overlay"] = self
            .engine
            .loaded
            .as_ref()
            .and_then(|l| l.card.as_deref())
            .is_some_and(|image| overlay_path(image).is_file())
            .into();
        if let Some(device) = self.loaded_device() {
            let next = self.folder_state.folders().folder(device);
            status["device"] = device.into();
            status["default_folder"] = self
                .folder_state
                .folders()
                .default_folder(device)
                .map(|p| p.display().to_string())
                .into();
            status["custom"] = self.folder_state.folders().choice(device).is_some().into();
            status["chosen_missing"] = self
                .folder_state
                .folders()
                .missing_choice(device)
                .map(|p| p.display().to_string())
                .into();
            status["next_folder"] = next.as_ref().map(|p| p.display().to_string()).into();
            status["reload_needed"] = (self
                .folder_state
                .mirror()
                .is_some_and(|m| Some(&m.dir) != next.as_ref()))
            .into();
        }
        Ok(status)
    }

    /// `card.folder_set {dir, device?}`: the user's folder for a device (the loaded one by default); no `dir`: back to
    /// `plus_drive/<device>/`. Saved in the host's choices file. A device without a path filesystem (the DN2) mirrors to the new folder
    /// at once; a device whose card is built from the folder (the DT2) takes it at the next load (`reload_needed`), and a mirror pass
    /// into a folder that holds the user's files before they were read into the card would replace them. The answer is `card.folder`'s.
    pub(super) fn rpc_card_folder_set(&mut self, p: &Params) -> RpcResult {
        let device = match p.opt_str("device")? {
            Some(d) => d.to_string(),
            None => self
                .loaded_device()
                .map(str::to_string)
                .ok_or_else(RpcError::no_firmware)?,
        };
        if !device_ok(&device) {
            return Err(RpcError::bad_params(format!(
                "not a device name: {device:?}"
            )));
        }
        let dir = p
            .opt_str("dir")?
            .filter(|d| !d.is_empty())
            .map(PathBuf::from);
        if dir.as_ref().is_some_and(|d| !d.is_absolute()) {
            return Err(RpcError::bad_params("dir must be an absolute path"));
        }
        self.folder_state
            .folders_mut()
            .set_choice(&device, dir.as_deref())
            .map_err(RpcError::bad_params)?;
        if self.folder_state.mirror_on() && self.loaded_device() == Some(device.as_str()) {
            let path_fs = self.card_layout().is_ok_and(|l| l.path_fs.is_some());
            if !path_fs {
                self.mirror_flush();
                self.mirror_select();
                self.mirror_reset();
                // the outcome (or the error) is in the answer
                let _ = self.mirror_pass();
            }
        }
        self.rpc_card_folder()
    }

    /// `card.sync`: mirror the store now (no wait for the quiet period); the answer is `card.folder`'s.
    pub(super) fn rpc_card_sync(&mut self) -> RpcResult {
        self.mirror_pass().map_err(RpcError::io)?;
        self.rpc_card_folder()
    }
}
