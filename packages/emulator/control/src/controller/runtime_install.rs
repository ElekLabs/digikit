//! Installing a runtime the controller built: it replaces the running one and starts the session over.

use super::*;

impl Controller {
    /// A runtime was installed: the session's own state starts over.
    pub(super) fn settle_install(&mut self) {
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
        self.settle_install();
    }
}
