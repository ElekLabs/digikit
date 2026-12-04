//! Guards and the PC probe armed in every runtime installed from now on.

use super::*;

impl Controller {
    /// `guard.set {protect: [{lo, hi, label?}], allow_pc: [{lo, hi}]}`: arm write-range guards
    /// (`hi` exclusive; addresses are integers or `"0x..."` strings). An empty `protect` disarms.
    pub(super) fn rpc_guard_set(&mut self, p: &Params) -> RpcResult {
        let (protect, allow_pc) =
            elektron_native_boot::parse_guard_spec(p.0).map_err(RpcError::bad_params)?;
        let (ranges, allowed) = (protect.len(), allow_pc.len());
        self.with_runtime(|r| {
            r.set_write_guards(protect, allow_pc);
            Ok(())
        })?;
        Ok(json!({"protect": ranges, "allow_pc": allowed}))
    }

    /// `pc.probe.set {task_ptr?, keep?, probes: [{pc, label?, words?: [addr], stack?, frame?}]}` or `{file, name?}` (the spec is the
    /// JSON file, or its member `name`): set the ColdFire PC probe
    /// (docs/INSTRUMENTATION.md "PC probe"). The spec is kept and armed in every runtime installed later, so a probe set
    /// before `firmware.load` or `restart` is active from reset; with a runtime loaded it is armed now too, and its hits
    /// start from zero. Empty `probes` removes it.
    pub(super) fn rpc_pc_probe_set(&mut self, p: &Params) -> RpcResult {
        let from_file = match p.opt_str("file")? {
            Some(path) => {
                let text = std::fs::read_to_string(path)
                    .map_err(|e| RpcError::io(format!("pc.probe.set: {path}: {e}")))?;
                let mut doc: Value = serde_json::from_str(&text)
                    .map_err(|e| RpcError::bad_params(format!("pc.probe.set: {path}: {e}")))?;
                if let Some(name) = p.opt_str("name")? {
                    doc = doc.get(name).cloned().ok_or_else(|| {
                        RpcError::bad_params(format!("pc.probe.set: no entry {name} in {path}"))
                    })?;
                }
                Some(doc)
            }
            None => None,
        };
        let spec = elektron_native_boot::parse_pc_probe_spec(from_file.as_ref().unwrap_or(p.0))
            .map_err(RpcError::bad_params)?;
        let count = spec.probes.len();
        if let Some(r) = self.engine.runtime.as_mut() {
            r.set_pc_probe(&spec);
        }
        self.engine.pc_probe = Some(spec).filter(|s| !s.probes.is_empty());
        Ok(json!({"probes": count}))
    }
}
