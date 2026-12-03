//! Installing a runtime the controller built: it replaces the running one and starts the session over.

use super::*;

impl Controller {
    pub(super) fn card_error(&self) -> Option<String> {
        self.read_error
            .as_ref()
            .and_then(|error| error.lock().ok().and_then(|mut slot| slot.take()))
    }

    pub(super) fn install(&mut self, mut runtime: Runtime, error: Option<ReadError>) {
        runtime.set_deliver_exceptions(self.deliver_exceptions);
        if let Some(spec) = &self.pc_probe {
            runtime.set_pc_probe(spec);
        }
        // DSP off on a device with a second CPU that runs a program: the mailbox responder answers instead (no peer audio, fast UI).
        if !self.dsp && runtime.has_peer_cpu() {
            runtime.use_peer_responder();
        }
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
        if let Some(source) = &self.pcm_source {
            runtime.observe_pcm_windows(source);
        }
        self.runtime = Some(runtime);
        self.flash_boot = None;
        self.overlay_set_aside = false;
        self.read_error = error;
        if std::mem::take(&mut self.want_auto_no) {
            self.auto_no = true;
        }
        self.schedule.clear();
        self.held.clear();
        self.epoch += 1;
        self.load_meter.reset();
        self.mirror_select();
        self.mirror_reset();
    }
}
