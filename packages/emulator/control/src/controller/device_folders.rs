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

pub(super) use crate::cards::display_path;

impl Controller {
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
            json!({"folder": self.folder_state.device_card_folder(device).map(|(dir, _)| dir.display().to_string())}),
        )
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
            .loaded()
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
            let path_fs = self.engine.card_layout().is_ok_and(|l| l.path_fs.is_some());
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
    /// `card.mirror_hold {hold}`: hold the mirror's own passes (a test that must see a change waiting), or release them. A flush at the
    /// end of a session or a device switch, and `card.sync`, still run.
    pub(super) fn rpc_card_mirror_hold(&mut self, p: &Params) -> RpcResult {
        let hold = p
            .get("hold")
            .and_then(Value::as_bool)
            .ok_or_else(|| RpcError::bad_params("hold must be a boolean"))?;
        match self.folder_state.mirror_mut() {
            Some(m) => m.hold(hold),
            None => return Err(RpcError::bad_params("no mirror is running")),
        }
        Ok(json!({"hold": hold}))
    }

    pub(super) fn rpc_card_sync(&mut self) -> RpcResult {
        self.mirror_pass().map_err(RpcError::io)?;
        self.rpc_card_folder()
    }
}
