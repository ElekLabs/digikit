//! Restoring a saved machine state into a runtime that has not run.

use super::*;

impl Engine {
    /// Refuse unless a runtime is loaded and has not run (a `state.load` needs the fresh runtime a firmware load just installed).
    pub(crate) fn require_unrun_runtime(&mut self) -> EngineResult<()> {
        self.with_runtime(|r| {
            if r.icount() != 0 {
                return Err(EngineError::bad_params(
                    "state.load needs a runtime that has not run: firmware.load first",
                ));
            }
            Ok(())
        })
    }

    /// Restore snapshot bytes into the runtime and start the session's bookkeeping over; the instruction count after.
    /// A refusal of the bytes is `FirmwareRejected` with the runtime's reason.
    pub(crate) fn restore_state(&mut self, data: &[u8]) -> EngineResult<u64> {
        let runtime = self.runtime.as_mut().ok_or_else(EngineError::no_firmware)?;
        runtime
            .restore_state(data)
            .map_err(|e| EngineError::new(ErrorKind::FirmwareRejected, e))?;
        runtime.resume_watch();
        let icount = runtime.icount();
        self.flash_boot = None;
        self.held.clear();
        self.epoch += 1;
        Ok(icount)
    }
}
