//! What a load asks of the host: the bookkeeping it keeps for the card a load mounts (the +Drive folder the card came from, the
//! module-store mirror, a card build in flight). The host owns those files and that state; the engine owns the decisions that use them.

use super::*;

/// The host's side of a load, lent to the engine for the length of one call.
pub trait LoadHost {
    /// The refusal for a request that arrives while a job runs; `before` is what the caller was about to do ("loading firmware"), or
    /// empty.
    fn busy(&self, engine: &Engine, before: &str) -> EngineError;

    /// A load begins: what the running firmware wrote (a pending debounce) goes to its own device's folder before the next load
    /// switches the mirror to the folder of the device it loads.
    fn before_load(&mut self, engine: &Engine);

    /// A load replaces the running firmware: its card build in flight ends with it.
    fn forget_card_job(&mut self);

    /// The image of the running card when it was built from a device folder.
    fn auto_card_image(&self) -> Option<PathBuf>;

    /// The folder a card of `device` is built from, with the files it takes (none: the load goes on without a folder card).
    fn device_card_folder(&self, device: &str) -> Option<(PathBuf, Vec<String>)>;

    /// The card `default_card` just built from a device folder, taken by the load that mounts it (`None`: forget the last one).
    fn note_next_auto(&mut self, built: Option<(PathBuf, PathBuf)>);

    /// Whether the card `image` comes from a synced +Drive folder (a quit writes the firmware's changes back to it).
    fn card_folder_synced(&self, image: &Path) -> bool;

    /// A load installed a runtime: settle what the host keeps for it (the card's +Drive folder, the mirror), whether or not the load
    /// went on to succeed.
    fn settle(&mut self, engine: &Engine, installed: Installed);
}

impl Engine {
    /// Whether the card `image` is one a quit saves and exports: a session card that was used, or one from a synced +Drive folder.
    pub fn card_synced(host: &dyn LoadHost, image: Option<&Path>) -> bool {
        let Some(image) = image else {
            return false;
        };
        if let Some(used) = cards::private_card(image) {
            return used;
        }
        host.card_folder_synced(image)
    }

    /// Hand the host what the last load installed, once the call that made it has returned.
    pub(in crate::engine) fn settle_load(&mut self, host: &mut dyn LoadHost) {
        if let Some(installed) = self.take_installed() {
            host.settle(self, installed);
        }
    }
}
