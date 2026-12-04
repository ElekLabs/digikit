//! Installing a runtime: it replaces the running one and starts the epoch over.

use super::*;

impl Engine {
    /// Arm a runtime the plumbing built with what holds for every runtime installed from now on. The plumbing arms its own switches
    /// (profilers) on it next, then calls `install`.
    pub(crate) fn arm(&self, runtime: &mut Runtime) {
        runtime.set_deliver_exceptions(self.deliver_exceptions);
        if let Some(spec) = &self.pc_probe {
            runtime.set_pc_probe(spec);
        }
        // DSP off on a device with a second CPU that runs a program: the mailbox responder answers instead (no peer audio, fast UI).
        if !self.dsp && runtime.has_peer_cpu() {
            runtime.use_peer_responder();
        }
    }

    /// Replace the running runtime with `runtime` (armed) and start the session's bookkeeping over.
    pub(crate) fn install(&mut self, mut runtime: Runtime) {
        if let Some(source) = &self.pcm_source {
            runtime.observe_pcm_windows(source);
        }
        self.runtime = Some(runtime);
        self.flash_boot = None;
        if std::mem::take(&mut self.want_auto_no) {
            self.auto_no = true;
        }
        self.schedule.clear();
        self.held.clear();
        self.epoch += 1;
    }
}
