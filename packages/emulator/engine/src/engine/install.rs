//! Installing a runtime: it replaces the running one and starts the epoch over.

use super::*;

impl Engine {
    /// Arm a runtime with what holds for every runtime installed from now on, then with the plumbing's switches (the profilers).
    fn arm(&self, runtime: &mut Runtime) {
        runtime.set_deliver_exceptions(self.deliver_exceptions);
        if let Some(spec) = &self.pc_probe {
            runtime.set_pc_probe(spec);
        }
        self.coverage.arm(runtime);
        // DSP off on a device with a second CPU that runs a program: the mailbox responder answers instead (no peer audio, fast UI).
        if !self.dsp && runtime.has_peer_cpu() {
            runtime.use_peer_responder();
        }
        // DIGI_PEER_WIRE_LOG=<dir>: a running peer program's mailbox exchanges, one file for each install (the link model's replay input).
        if runtime.has_peer_cpu()
            && let Some(dir) = std::env::var_os("DIGI_PEER_WIRE_LOG")
        {
            let file = std::path::Path::new(&dir).join(format!(
                "{}-{}.exch",
                std::process::id(),
                self.epoch + 1
            ));
            if let Err(error) = std::fs::create_dir_all(&dir)
                .map_err(|e| e.to_string())
                .and_then(|()| runtime.record_peer_wire(&file))
            {
                eprintln!("DIGI_PEER_WIRE_LOG: {error}");
            }
        }
        self.arming.arm(runtime);
    }

    /// Arm `runtime`, replace the running one with it (on the card read through `read_error`) and start the session's bookkeeping over.
    pub fn install(&mut self, mut runtime: Runtime, read_error: Option<CardReadError>) {
        self.retire_coverage();
        self.arm(&mut runtime);
        if let Some(source) = &self.pcm_source {
            runtime.observe_pcm_windows(source);
        }
        self.runtime = Some(runtime);
        self.read_error = read_error;
        self.overlay_set_aside = false;
        self.flash_boot = None;
        // each runtime has its own request: one that the runtime before never got to press ends with it
        self.auto_no = std::mem::take(&mut self.want_auto_no);
        self.schedule.clear();
        self.held.clear();
        self.epoch += 1;
        self.wake_idle();
    }
}
