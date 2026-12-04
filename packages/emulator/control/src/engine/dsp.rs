//! The DSP: peeks, the DDR monitor and the patch.

use sharc_peer::{ddr_monitor::DdrMonitorCommand, dsp_patch::DspPatch};

use super::*;

impl Engine {
    /// DSP memory bytes (`None` where the engine does not know the byte).
    pub(crate) fn peek_dsp(&mut self, addr: u32, len: usize) -> EngineResult<Vec<Option<u8>>> {
        self.with_runtime(|r| {
            r.peek_dsp(addr, len)
                .map_err(|e| EngineError::new(ErrorKind::AudioUnavailable, e))
        })
    }

    /// One exact 32-bit DSP word, including compact MMR addresses; `None` for unknown or unmodelled words.
    pub(crate) fn peek_dsp_word(&mut self, addr: u32) -> EngineResult<Option<u32>> {
        self.with_runtime(|r| {
            r.peek_dsp_word(addr)
                .map_err(|e| EngineError::new(ErrorKind::AudioUnavailable, e))
        })
    }

    /// Act on the DDR monitor of the active coupled DSP.
    pub(crate) fn dsp_ddr_monitor(&mut self, command: DdrMonitorCommand) -> EngineResult<Value> {
        self.with_runtime(|r| {
            r.dsp_ddr_monitor(command)
                .map(|status| json!(status))
                .map_err(|e| EngineError::new(ErrorKind::AudioUnavailable, e))
        })
    }

    /// Inject a DSP patch into the running firmware's DSP: what it changed.
    pub(crate) fn dsp_patch(&mut self, patch: DspPatch) -> EngineResult<Value> {
        if let (Some(base), Some(loaded)) = (&patch.base_sha256, &self.loaded)
            && *base != loaded.base_sha
            && !base.bytes().all(|b| b == b'0')
        {
            return Err(EngineError::new(
                ErrorKind::FirmwareRejected,
                "the patch's BASE is not the running firmware",
            ));
        }
        self.with_runtime(|r| {
            r.inject_dsp_patch(patch)
                .map(|injected| json!(injected))
                .map_err(|e| EngineError::new(ErrorKind::AudioUnavailable, e))
        })
    }
}
