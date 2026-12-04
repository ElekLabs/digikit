//! Installing a runtime the controller built: it replaces the running one and starts the session over.

use super::*;

impl Controller {
    // split: phase 3
    pub(super) fn card_error(&self) -> Option<String> {
        self.read_error
            .as_ref()
            .and_then(|error| error.lock().ok().and_then(|mut slot| slot.take()))
    }

    pub(super) fn install(&mut self, mut runtime: Runtime, error: Option<ReadError>) {
        self.engine.arm(&mut runtime);
        self.profiling.set_sharc_base((0, 0, 0));
        #[cfg(feature = "cf-profile")]
        if self.profiling.cf_wanted() {
            runtime.set_cf_profile(true);
            self.profiling.cf_rearmed();
        }
        #[cfg(feature = "cf-profile")]
        if self.profiling.peer_wanted() && runtime.set_peer_profile(true) {
            self.profiling.peer_rearmed();
        }
        // A runtime without a DSP session answers false: it does not count and does not fail the install.
        #[cfg(feature = "sharc-profile")]
        if self.profiling.sharc_wanted() && runtime.set_sharc_profile(true) {
            self.profiling.sharc_rearmed();
        }
        self.engine.install(runtime);
        self.overlay_set_aside = false;
        self.read_error = error;
        self.load_meter.reset();
        self.mirror_select();
        self.mirror_reset();
    }
}
