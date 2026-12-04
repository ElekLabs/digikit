//! Guards, the PC probe, CPU exceptions and the reports read from the runtime.

use super::*;

impl Engine {
    /// Arm write-range guards (an empty `protect` disarms).
    pub(crate) fn set_guards(
        &mut self,
        protect: Vec<elektron_native_boot::GuardRange>,
        allow_pc: Vec<(u32, u32)>,
    ) -> EngineResult<()> {
        self.with_runtime(|r| {
            r.set_write_guards(protect, allow_pc);
            Ok(())
        })
    }

    pub(crate) fn guard_report(&mut self) -> EngineResult<Value> {
        self.with_runtime(|r| Ok(serde_json::to_value(r.guard_report()).unwrap_or(Value::Null)))
    }

    pub(crate) fn clear_guards(&mut self) -> EngineResult<()> {
        self.with_runtime(|r| {
            r.clear_guard_hits();
            Ok(())
        })
    }

    /// Keep the PC probe for every runtime installed from now on, and arm it in the running one: its hits start from zero.
    pub(crate) fn set_pc_probe(&mut self, spec: elektron_native_boot::PcProbeSpec) {
        if let Some(r) = self.runtime.as_mut() {
            r.set_pc_probe(&spec);
        }
        self.pc_probe = Some(spec).filter(|s| !s.probes.is_empty());
    }

    pub(crate) fn pc_probe_report(&mut self) -> EngineResult<Value> {
        self.with_runtime(|r| Ok(r.pc_probe_report()))
    }

    pub(crate) fn clear_pc_probe(&mut self) -> EngineResult<()> {
        self.with_runtime(|r| {
            r.clear_pc_probe();
            Ok(())
        })
    }

    /// Whether CPU exceptions run the guest's handler: set for every runtime installed from now on and the running one.
    pub(crate) fn set_deliver_exceptions(&mut self, deliver: bool) {
        self.deliver_exceptions = deliver;
        if let Some(r) = self.runtime.as_mut() {
            r.set_deliver_exceptions(deliver);
        }
    }

    pub(crate) fn diagnostics(&mut self) -> EngineResult<Value> {
        self.with_runtime(|r| Ok(r.diagnostics()))
    }

    pub(crate) fn audio_report(&mut self) -> EngineResult<Value> {
        self.with_runtime(|r| Ok(r.audio_status().unwrap_or(Value::Null)))
    }

    /// The digest of the saved state; `arch` leaves out the counters of how the instructions were run.
    pub(crate) fn state_digest(&mut self, arch: bool) -> EngineResult<String> {
        self.with_runtime(|r| {
            if arch {
                r.state_digest_arch()
            } else {
                r.state_digest()
            }
            .map_err(EngineError::guest_fault)
        })
    }
}
