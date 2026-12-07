//! Boot and soft reset: the plumbing around the engine's restart of a patched image after a guest reset.

use super::*;

impl Controller {
    /// The guest asked for a soft reset (RCM.RCR): boot the same patched firmware again from the reset entry, on the card as the
    /// guest left it (its writes laid over the image), with coupled DSP audio when available.
    pub(super) fn soft_reset(&mut self) {
        let reset = match self.engine.begin_soft_reset() {
            Ok(reset) => reset,
            Err(_) => {
                self.finish_job(Err(RpcError::new(
                    code::GUEST_FAULT,
                    "boot loop: the restart failed",
                )));
                self.engine.pause();
                return;
            }
        };
        let (tx, _rx) = mpsc::channel();
        // A reset during boot continues the original load request, as the coupled worker does.
        let boot_reply = reset
            .continues
            .and_then(|ticket| self.replies.remove(&ticket));
        let reply = boot_reply.as_ref().unwrap_or(&tx);
        let mut report = reset.report;
        match self.load_patched(
            reset.bytes,
            reset.card,
            reset.new,
            reset.base_sha,
            reset.base_bytes,
            &mut report,
            Start::Cold,
            None,
            reply,
        ) {
            Ok(true) => self.engine.reset_boot_started(reset.flash_boot),
            Ok(false) => {
                let reason = "the boot was installed without a worker";
                self.engine.reset_failed(reason);
                let _ = reply.send(Err(RpcError::new(code::GUEST_FAULT, reason)));
            }
            Err(e) => {
                self.engine.reset_failed(&e.message);
                let _ = reply.send(Err(e));
            }
        }
    }

    /// Finish an old-runtime target, or continue a cold boot with the coupled path's reset bound.
    pub(super) fn handle_reset(&mut self) {
        match self.engine.reset_step() {
            ResetStep::Idle => {}
            ResetStep::EndJob => {
                // Targets belong to the old runtime. Do not keep stepping it after RCM.RCR.
                self.finish_job(Ok(json!({"runtime_replaced": true})));
            }
            ResetStep::GiveUp { count } => {
                self.finish_job(Err(RpcError::new(
                    code::GUEST_FAULT,
                    "boot loop: the restart failed",
                )));
                self.engine.give_up_reset(count);
            }
            ResetStep::Reboot => self.soft_reset(),
        }
    }
}

#[cfg(test)]
mod tests;
