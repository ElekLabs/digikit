//! The device folders of the card: which host folder each device's card and module store use, the mirror that follows it, and the card
//! the running session was built from.

use super::*;

/// `plus_drive/` for the device folders: `$DIGI_PLUS_DRIVE`, else the repository's (the app runs from a checkout). None outside one.
fn default_plus_drive_root(repo_root: Option<&Path>) -> Option<PathBuf> {
    std::env::var_os("DIGI_PLUS_DRIVE")
        .map(PathBuf::from)
        .or_else(|| {
            runtime_patch::find_root(repo_root)
                .ok()
                .map(|root| root.join("plus_drive"))
        })
}

pub(super) struct FolderState {
    /// The module store mirrored to the folder of the loaded device (`card.folder`, `card.sync`); `mirror_select` follows the device.
    mirror: Option<Mirror>,
    /// The mirror runs (`--mirror-dir` or the device folders with sync).
    mirror_on: bool,
    /// `--mirror-dir`: the folder of the first device that loads.
    mirror_first: Option<PathBuf>,
    /// The folder of each device (the user's choices and the defaults).
    folders: DeviceFolders,
    /// Build the card of a load from the device's folder (`device_folders` is set).
    device_cards: bool,
    /// Export the card's changes to the device's folder on quit (`device_folders.sync`).
    sync: bool,
    /// The running card was built from this device folder: (image, folder). A card the user chose (samples) is not.
    auto_card: Option<(PathBuf, PathBuf)>,
    /// The card `default_card` just built from a device folder, taken by the load that mounts it.
    next_auto: Option<(PathBuf, PathBuf)>,
    /// `Config::plusdrive_out_dir`: where mirror backups go when `$DIGI_PLUSDRIVE_OUT` is not set.
    plusdrive_out_dir: Option<PathBuf>,
}

impl FolderState {
    pub(super) fn new(
        device_folders: Option<&DeviceFoldersConfig>,
        mirror_dir: Option<PathBuf>,
        repo_root: Option<&Path>,
        plusdrive_out_dir: Option<PathBuf>,
    ) -> Self {
        Self {
            mirror: None,
            mirror_on: mirror_dir.is_some() || device_folders.is_some_and(|f| f.sync),
            mirror_first: mirror_dir,
            device_cards: device_folders.is_some(),
            sync: device_folders.is_some_and(|f| f.sync),
            folders: match device_folders {
                Some(f) => DeviceFolders::new(
                    f.root
                        .clone()
                        .or_else(|| default_plus_drive_root(repo_root)),
                    f.choices.clone(),
                ),
                None => DeviceFolders::default(),
            },
            auto_card: None,
            next_auto: None,
            plusdrive_out_dir,
        }
    }

    pub(super) fn plusdrive_out_dir(&self) -> Option<&PathBuf> {
        self.plusdrive_out_dir.as_ref()
    }

    pub(super) fn folders(&self) -> &DeviceFolders {
        &self.folders
    }

    pub(super) fn folders_mut(&mut self) -> &mut DeviceFolders {
        &mut self.folders
    }

    pub(super) fn device_cards(&self) -> bool {
        self.device_cards
    }

    pub(super) fn sync(&self) -> bool {
        self.sync
    }

    pub(super) fn mirror(&self) -> Option<&Mirror> {
        self.mirror.as_ref()
    }

    pub(super) fn mirror_mut(&mut self) -> Option<&mut Mirror> {
        self.mirror.as_mut()
    }

    pub(super) fn set_mirror(&mut self, mirror: Option<Mirror>) {
        self.mirror = mirror;
    }

    pub(super) fn mirror_on(&self) -> bool {
        self.mirror_on
    }

    pub(super) fn take_mirror_first(&mut self) -> Option<PathBuf> {
        self.mirror_first.take()
    }

    /// The image of the running card when it was built from a device folder.
    pub(super) fn auto_card_image(&self) -> Option<&PathBuf> {
        self.auto_card.as_ref().map(|(image, _)| image)
    }

    pub(super) fn clear_auto_card(&mut self) {
        self.auto_card = None;
    }

    pub(super) fn set_auto_card(&mut self, image: PathBuf, dir: PathBuf) {
        self.auto_card = Some((image, dir));
    }

    /// Whether `default_card` just built `image` from a device folder.
    pub(super) fn next_auto_is(&self, image: &Path) -> bool {
        self.next_auto.as_ref().is_some_and(|(i, _)| i == image)
    }

    pub(super) fn take_next_auto(&mut self) -> Option<(PathBuf, PathBuf)> {
        self.next_auto.take()
    }

    pub(super) fn clear_next_auto(&mut self) {
        self.next_auto = None;
    }

    pub(super) fn set_next_auto(&mut self, image: PathBuf, dir: PathBuf) {
        self.next_auto = Some((image, dir));
    }

    /// The folder a card of `device` is built from, with the files it takes: the device's folder (the user's choice, the launcher's,
    /// else `plus_drive/<device>/`) when it exists and holds something the device's card takes.
    pub(super) fn device_card_folder(&self, device: &str) -> Option<(PathBuf, Vec<String>)> {
        if !self.device_cards() {
            return None;
        }
        let dir = self
            .folders()
            .folder(device)
            .filter(|d| d.is_dir())?;
        let files = cards::device_files(device, &dir)
            .ok()
            .filter(|f| !f.is_empty())?;
        Some((dir, files))
    }
}
