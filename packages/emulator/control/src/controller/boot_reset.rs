//! Boot and soft reset: the plumbing around the engine's restart of a patched image after a guest reset.

use super::*;
use crate::engine::SoftResetOutcome;

impl Controller {
    /// The guest asked for a soft reset (RCM.RCR): boot the same patched firmware again from the reset entry, on the card as the
    /// guest left it (its writes laid over the image), with coupled DSP audio when available.
    pub(super) fn soft_reset(&mut self) {
        let outcome = {
            let (engine, mut host) = self.engine_host();
            engine.soft_reset(&mut host)
        };
        match outcome {
            SoftResetOutcome::NoRestart => {
                self.finish_job(Err(RpcError::new(
                    code::GUEST_FAULT,
                    "boot loop: the restart failed",
                )));
                self.engine.pause();
            }
            SoftResetOutcome::Started { continues, ticket } => {
                if let Some(reply) = continues.and_then(|old| self.replies.remove(&old)) {
                    self.replies.insert(ticket, reply);
                }
            }
            SoftResetOutcome::Failed { continues, error } => {
                if let Some(reply) = continues.and_then(|old| self.replies.remove(&old)) {
                    let _ = reply.send(Err(error.into()));
                }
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

/// The patched load a soft reset runs, with the reply registered for the boot it starts (what the tests drive).
#[cfg(test)]
impl Controller {
    #[allow(clippy::too_many_arguments)]
    fn load_patched(
        &mut self,
        bytes: Vec<u8>,
        card: Option<PathBuf>,
        new: crate::firmware::Analysis,
        base_sha: String,
        base_bytes: Option<Vec<u8>>,
        report: &mut Value,
        start: crate::engine::Start,
        initial_buttons: Option<&[(u8, bool)]>,
        reply: &RpcReply,
    ) -> Result<bool, RpcError> {
        let (engine, mut host) = self.engine_host();
        let ticket = engine.load_patched(
            &mut host,
            bytes,
            card,
            new,
            base_sha,
            base_bytes,
            report,
            start,
            initial_buttons,
            None,
        )?;
        if let Some(ticket) = ticket {
            self.replies.insert(ticket, reply.clone());
        }
        Ok(ticket.is_some())
    }
}

#[cfg(test)]
mod tests;
