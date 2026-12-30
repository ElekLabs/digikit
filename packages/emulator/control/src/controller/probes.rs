//! Guards and the PC probe armed in every runtime installed from now on.

use super::*;

impl Controller {
    /// `guard.set {protect: [{lo, hi, label?}], allow_pc: [{lo, hi}]}`: arm write-range guards
    /// (`hi` exclusive; addresses are integers or `"0x..."` strings). An empty `protect` disarms.
    pub(super) fn rpc_guard_set(&mut self, p: &Params) -> RpcResult {
        let (ranges, allowed) = self.engine.arm_guards(p.0)?;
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
        let count = self
            .engine
            .arm_pc_probe(from_file.as_ref().unwrap_or(p.0))?;
        Ok(json!({"probes": count}))
    }
}

impl Controller {
    /// `coverage.start {ranges: [[lo, hi], ...]}`: record which ColdFire instructions run in the `[lo, hi)` ranges (integers) from now on,
    /// in this runtime and in every runtime installed later, so a call before `firmware.load` records the boot. Earlier hits are dropped.
    pub(super) fn rpc_coverage_start(&mut self, p: &Params) -> RpcResult {
        let list = p
            .get("ranges")
            .and_then(Value::as_array)
            .ok_or_else(|| RpcError::bad_params("coverage.start: ranges must be an array"))?;
        let mut ranges = Vec::new();
        for r in list {
            let pair = r.as_array().filter(|a| a.len() == 2);
            let bound = |i: usize| {
                pair.and_then(|a| a[i].as_u64())
                    .and_then(|v| u32::try_from(v).ok())
            };
            match (bound(0), bound(1)) {
                (Some(lo), Some(hi)) => ranges.push((lo, hi)),
                _ => {
                    return Err(RpcError::bad_params(
                        "coverage.start: each range is [lo, hi] with u32 integers",
                    ));
                }
            }
        }
        self.engine.coverage_start(&ranges);
        Ok(json!({"ranges": ranges.len()}))
    }

    /// `coverage.dump {reset?}`: `{generation, ranges: [[lo, hi], ...], hits: [addr, ...], retired: [{generation, hits}]}` (`ranges` is empty while off): the start addresses of the instructions run
    /// in the ranges since the start or the last reset, ascending: `hits` those of the running runtime, `retired` those of each runtime a
    /// reload replaced, apart (addresses of different generations name different code). `reset: true` begins the next window (the recording stays on).
    pub(super) fn rpc_coverage_dump(&mut self, p: &Params) -> RpcResult {
        let reset = p.get("reset").and_then(Value::as_bool).unwrap_or(false);
        let dump = self.engine.coverage_dump(reset);
        let retired: Vec<Value> = dump
            .retired
            .into_iter()
            .map(|(generation, hits)| json!({"generation": generation, "hits": hits}))
            .collect();
        Ok(
            json!({"generation": dump.generation, "ranges": dump.ranges, "hits": dump.hits, "retired": retired}),
        )
    }
}
