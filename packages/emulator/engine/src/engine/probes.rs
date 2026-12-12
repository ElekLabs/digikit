//! Guards, the PC probe, CPU exceptions and the reports read from the runtime.

use super::*;

impl Engine {
    /// Arm write-range guards (an empty `protect` disarms).
    pub fn set_guards(
        &mut self,
        protect: Vec<elektron_native_boot::GuardRange>,
        allow_pc: Vec<(u32, u32)>,
    ) -> EngineResult<()> {
        self.with_runtime(|r| {
            r.set_write_guards(protect, allow_pc);
            Ok(())
        })
    }

    /// Arm write-range guards from their JSON spec (`{protect: [{lo, hi, label?}], allow_pc: [{lo, hi}]}`; `hi` exclusive; addresses
    /// are integers or `"0x..."` strings). The numbers of ranges armed.
    pub fn arm_guards(&mut self, spec: &Value) -> EngineResult<(usize, usize)> {
        let (protect, allow_pc) =
            elektron_native_boot::parse_guard_spec(spec).map_err(EngineError::bad_params)?;
        let counts = (protect.len(), allow_pc.len());
        self.set_guards(protect, allow_pc)?;
        Ok(counts)
    }

    /// Set the PC probe from its JSON spec (`{task_ptr?, keep?, probes: [{pc, label?, words?, stack?, frame?}]}`; empty `probes`
    /// removes it); the number of probes.
    pub fn arm_pc_probe(&mut self, spec: &Value) -> EngineResult<usize> {
        let spec =
            elektron_native_boot::parse_pc_probe_spec(spec).map_err(EngineError::bad_params)?;
        let count = spec.probes.len();
        self.set_pc_probe(spec);
        Ok(count)
    }

    pub fn guard_report(&mut self) -> EngineResult<Value> {
        self.with_runtime(|r| Ok(serde_json::to_value(r.guard_report()).unwrap_or(Value::Null)))
    }

    pub fn clear_guards(&mut self) -> EngineResult<()> {
        self.with_runtime(|r| {
            r.clear_guard_hits();
            Ok(())
        })
    }

    /// Keep the PC probe for every runtime installed from now on, and arm it in the running one: its hits start from zero.
    pub fn set_pc_probe(&mut self, spec: elektron_native_boot::PcProbeSpec) {
        if let Some(r) = self.runtime.as_mut() {
            r.set_pc_probe(&spec);
        }
        self.pc_probe = Some(spec).filter(|s| !s.probes.is_empty());
    }

    pub fn pc_probe_report(&mut self) -> EngineResult<Value> {
        self.with_runtime(|r| Ok(r.pc_probe_report()))
    }

    pub fn clear_pc_probe(&mut self) -> EngineResult<()> {
        self.with_runtime(|r| {
            r.clear_pc_probe();
            Ok(())
        })
    }

    /// Start recording guest coverage of the `[lo, hi)` ranges (see `coldfire::coverage`).
    pub fn coverage_start(&mut self, ranges: &[(u32, u32)]) -> EngineResult<()> {
        self.with_runtime(|r| {
            r.coverage_start(ranges);
            Ok(())
        })
    }

    pub fn coverage_stop(&mut self) -> EngineResult<()> {
        self.with_runtime(|r| {
            r.coverage_stop();
            Ok(())
        })
    }

    pub fn coverage_hits(&mut self) -> EngineResult<Vec<u32>> {
        self.with_runtime(|r| Ok(r.coverage_hits()))
    }

    /// Whether CPU exceptions run the guest's handler: set for every runtime installed from now on and the running one.
    pub fn set_deliver_exceptions(&mut self, deliver: bool) {
        self.deliver_exceptions = deliver;
        if let Some(r) = self.runtime.as_mut() {
            r.set_deliver_exceptions(deliver);
        }
    }

    pub fn diagnostics(&mut self) -> EngineResult<Value> {
        self.with_runtime(|r| Ok(r.diagnostics()))
    }

    pub fn audio_report(&mut self) -> EngineResult<Value> {
        self.with_runtime(|r| Ok(r.audio_status().unwrap_or(Value::Null)))
    }

    /// The digest of the saved state; `arch` leaves out the counters of how the instructions were run.
    pub fn state_digest(&mut self, arch: bool) -> EngineResult<String> {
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
