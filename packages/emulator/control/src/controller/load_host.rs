//! The controller's side of a load, lent to the engine for one call: the +Drive folders, the mirror and the card build in flight.

use super::*;
use crate::engine::{Installed, InstalledAs, LoadHost};

/// The parts of the controller a load touches besides the engine, borrowed so the engine can be called with them.
pub(super) struct Host<'a> {
    pub(super) folder_state: &'a mut FolderState,
    pub(super) card_folder: &'a mut Option<CardFolder>,
    pub(super) startup_card_folder: &'a mut Option<CardSource>,
    pub(super) card_job: &'a mut Option<CardJob>,
    pub(super) card_last: &'a mut Value,
    pub(super) replies: &'a mut HashMap<Ticket, RpcReply>,
    pub(super) load_meter: &'a mut load::Meter,
}

impl Controller {
    /// The engine and the host side of a load, for `engine.firmware_load(&mut host, ..)` and its relatives.
    pub(super) fn engine_host(&mut self) -> (&mut Engine, Host<'_>) {
        (
            &mut self.engine,
            Host {
                folder_state: &mut self.folder_state,
                card_folder: &mut self.card_folder,
                startup_card_folder: &mut self.startup_card_folder,
                card_job: &mut self.card_job,
                card_last: &mut self.card_last,
                replies: &mut self.replies,
                load_meter: &mut self.load_meter,
            },
        )
    }
}

impl Host<'_> {
    /// Stop a running card job; whether there was one.
    pub(super) fn cancel_card(&mut self) -> bool {
        let Some(job) = self.card_job.take() else {
            return false;
        };
        job.build.cancel();
        if let Some(reply) = job.ticket.and_then(|ticket| self.replies.remove(&ticket)) {
            let _ = reply.send(Err(RpcError::new(code::CANCELLED, "card load cancelled")));
        }
        *self.card_last = json!({"state": "idle", "message": "Card load cancelled"});
        true
    }

    /// A runtime was installed: the session's own state starts over.
    pub(super) fn settle_install(&mut self, engine: &Engine) {
        self.load_meter.reset();
        self.folder_state.mirror_select(engine);
        self.folder_state.mirror_reset(engine);
    }

    /// The first load that mounts a card image takes the startup `--card-folder`: that card's +Drive folder.
    pub(super) fn adopt_card_folder(&mut self, card: Option<&PathBuf>) {
        // A card `default_card` built from the device's folder: that folder is its +Drive folder.
        self.folder_state.clear_auto_card();
        if card.is_some_and(|image| cards::private_card(image).is_some()) {
            *self.card_folder = None;
            return;
        }
        if let Some((image, dir)) = self.folder_state.take_next_auto()
            && card == Some(&image)
        {
            *self.card_folder = Some(CardFolder {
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
        *self.card_folder = Some(CardFolder {
            image: card.clone(),
            dir: source.dir,
            sync: source.sync,
            out: source.out,
        });
    }
}

impl LoadHost for Host<'_> {
    fn busy(&self, engine: &Engine, before: &str) -> EngineError {
        busy_error(engine, self.card_job.as_ref(), before)
    }

    fn before_load(&mut self, engine: &Engine) {
        self.folder_state.mirror_flush(engine);
        self.folder_state.clear_next_auto();
    }

    fn forget_card_job(&mut self) {
        self.cancel_card();
        *self.card_last = json!({"state": "idle"});
    }

    fn auto_card_image(&self) -> Option<PathBuf> {
        self.folder_state.auto_card_image().cloned()
    }

    fn device_card_folder(&self, device: &str) -> Option<(PathBuf, Vec<String>)> {
        self.folder_state.device_card_folder(device)
    }

    fn note_next_auto(&mut self, built: Option<(PathBuf, PathBuf)>) {
        match built {
            Some((image, dir)) => self.folder_state.set_next_auto(image, dir),
            None => self.folder_state.clear_next_auto(),
        }
    }

    fn card_folder_synced(&self, image: &Path) -> bool {
        self.card_folder
            .as_ref()
            .is_some_and(|f| f.sync && f.image == image)
            || self.startup_card_folder.as_ref().is_some_and(|s| s.sync)
            || (self.folder_state.sync() && self.folder_state.next_auto_is(image))
    }

    fn settle(&mut self, engine: &Engine, installed: Installed) {
        let adopt = match installed.how {
            InstalledAs::Stock | InstalledAs::StockOver => true,
            InstalledAs::PatchedPair => installed
                .card
                .as_deref()
                .is_some_and(|image| cards::private_card(image).is_some()),
            InstalledAs::PatchedCold => false,
        };
        if adopt {
            self.adopt_card_folder(installed.card.as_ref());
        }
        self.settle_install(engine);
    }
}

/// The host steps the UI and the request adapters take on the controller's own state.
impl Controller {
    pub(super) fn cancel_card(&mut self) -> bool {
        self.engine_host().1.cancel_card()
    }

    pub(super) fn settle_install(&mut self) {
        let (engine, mut host) = self.engine_host();
        host.settle_install(engine);
    }

    pub(super) fn adopt_card_folder(&mut self, card: Option<&PathBuf>) {
        self.engine_host().1.adopt_card_folder(card);
    }

    /// Whether the card `image` is one a quit saves and exports.
    pub(super) fn card_synced(&mut self, image: Option<&Path>) -> bool {
        let (_, host) = self.engine_host();
        Engine::card_synced(&host, image)
    }
}
