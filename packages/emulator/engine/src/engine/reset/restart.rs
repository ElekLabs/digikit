//! Booting the same patched firmware again after a guest reset (RCM.RCR), with coupled DSP audio when available.

use super::*;

/// How the boot after a guest reset went.
pub enum SoftResetOutcome {
    /// No restart is possible: the caller ends the running job (if any) with a boot-loop error and pauses the guest.
    NoRestart,
    /// The boot started. The request that waited for `continues` (the boot job this reset interrupted) now waits for `ticket`.
    Started {
        continues: Option<Ticket>,
        ticket: Ticket,
    },
    /// The boot did not start: answer the request that waited for `continues` with `error`.
    Failed {
        continues: Option<Ticket>,
        error: EngineError,
    },
}

impl Engine {
    /// The guest asked for a soft reset (RCM.RCR): boot the same patched firmware again from the reset entry, on the card as the guest
    /// left it (its writes laid over the image), with coupled DSP audio when available.
    pub fn soft_reset(&mut self, host: &mut dyn LoadHost) -> SoftResetOutcome {
        let Ok(reset) = self.begin_soft_reset() else {
            return SoftResetOutcome::NoRestart;
        };
        // A reset during boot continues the original load request, as the coupled worker does.
        let continues = reset.continues;
        let mut report = reset.report;
        match self.load_patched(
            host,
            reset.bytes,
            reset.card,
            reset.new,
            reset.base_sha,
            reset.base_bytes,
            &mut report,
            Start::Cold,
            (!reset.initial_buttons.is_empty()).then_some(reset.initial_buttons.as_slice()),
            None,
        ) {
            Ok(Some(ticket)) => {
                self.reset_boot_started(reset.flash_boot);
                SoftResetOutcome::Started { continues, ticket }
            }
            Ok(None) => {
                let reason = "the boot was installed without a worker";
                self.reset_failed(reason);
                SoftResetOutcome::Failed {
                    continues,
                    error: EngineError::guest_fault(reason),
                }
            }
            Err(error) => {
                self.reset_failed(&error.message);
                SoftResetOutcome::Failed { continues, error }
            }
        }
    }
}
