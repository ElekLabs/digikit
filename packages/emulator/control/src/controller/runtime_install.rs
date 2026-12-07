//! Installing a runtime the controller built: it replaces the running one and starts the session over.

use super::*;

impl Controller {
    // split: phase 3
    pub(super) fn card_error(&self) -> Option<String> {
        self.read_error
            .as_ref()
            .and_then(|error| error.lock().ok().and_then(|mut slot| slot.take()))
    }

    pub(super) fn install(&mut self, runtime: Runtime, error: Option<ReadError>) {
        self.engine.install(runtime);
        self.settle_install(error);
    }

    /// A runtime was installed: the session's own state starts over.
    fn settle_install(&mut self, error: Option<ReadError>) {
        self.overlay_set_aside = false;
        self.read_error = error;
        self.load_meter.reset();
        self.mirror_select();
        self.mirror_reset();
    }

    /// Settle what a load installed, once the engine call has returned (whether or not the load went on to succeed): the card's
    /// +Drive folder, then the session's own state.
    pub(super) fn settle_load(&mut self) {
        let Some(installed) = self.engine.take_installed() else {
            return;
        };
        let adopt = match installed.how {
            engine::InstalledAs::Stock | engine::InstalledAs::StockOver => true,
            engine::InstalledAs::PatchedPair => installed
                .card
                .as_deref()
                .is_some_and(|image| cards::private_card(image).is_some()),
            engine::InstalledAs::PatchedCold => false,
        };
        if adopt {
            self.adopt_card_folder(installed.card.as_ref());
        }
        self.settle_install(installed.card_error);
    }
}
