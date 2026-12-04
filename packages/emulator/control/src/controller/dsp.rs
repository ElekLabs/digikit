//! The DSP requests: peeks, the DDR monitor and the patch.

use super::*;

impl Controller {
    /// `dsp.peek {addr, len}`: DSP memory bytes as a hex string (`??` where
    /// the engine does not know the byte), at most 64 KiB.
    pub(super) fn rpc_dsp_peek(&mut self, p: &Params) -> RpcResult {
        let addr = u32::try_from(p.u64("addr")?)
            .map_err(|_| RpcError::bad_params("addr is a 32-bit byte address"))?;
        let len = usize::try_from(p.u64("len")?).unwrap_or(usize::MAX);
        if len == 0 || len > 65_536 {
            return Err(RpcError::bad_params("len is 1 to 65536"));
        }
        let bytes = self.with_runtime(|r| {
            r.peek_dsp(addr, len)
                .map_err(|e| RpcError::new(code::AUDIO_UNAVAILABLE, e))
        })?;
        let hex: String = bytes
            .iter()
            .map(|b| b.map_or("??".to_string(), |b| format!("{b:02x}")))
            .collect();
        let unknown = bytes.iter().filter(|b| b.is_none()).count();
        Ok(json!({"addr": addr, "len": len, "hex": hex, "unknown": unknown}))
    }

    /// `dsp.peek_word {addr}`: one exact 32-bit DSP word, including compact
    /// MMR addresses. Unknown/unmodeled words remain null; no byte alignment.
    pub(super) fn rpc_dsp_peek_word(&mut self, p: &Params) -> RpcResult {
        let addr = u32::try_from(p.u64("addr")?)
            .map_err(|_| RpcError::bad_params("addr is a 32-bit DSP word address"))?;
        let value = self.with_runtime(|r| {
            r.peek_dsp_word(addr)
                .map_err(|e| RpcError::new(code::AUDIO_UNAVAILABLE, e))
        })?;
        Ok(json!({"addr": addr, "value": value}))
    }

    /// Actions apply to the active coupled DSP. Event kind names describe
    /// helper paths, including host peeks; they do not prove guest provenance.
    pub(super) fn rpc_dsp_ddr_monitor(&mut self, p: &Params) -> RpcResult {
        use sharc_peer::ddr_monitor::{DdrMonitorCommand, DdrMonitorRange};
        let command = match p.opt_str("action")?.unwrap_or("status") {
            "status" => DdrMonitorCommand::Status,
            "clear" => DdrMonitorCommand::Clear,
            "disarm" => DdrMonitorCommand::Disarm,
            "arm" => {
                let address = |key| {
                    u32::try_from(p.u64(key)?).map_err(|_| {
                        RpcError::bad_params("start and end are 32-bit byte addresses")
                    })
                };
                DdrMonitorCommand::Arm(DdrMonitorRange {
                    start: address("start")?,
                    end: address("end")?,
                })
            }
            _ => {
                return Err(RpcError::bad_params(
                    "action is arm, status, clear or disarm",
                ));
            }
        };
        command.validate().map_err(RpcError::bad_params)?;
        let status = self.with_runtime(|r| {
            r.dsp_ddr_monitor(command)
                .map_err(|e| RpcError::new(code::AUDIO_UNAVAILABLE, e))
        })?;
        Ok(json!(status))
    }

    pub(super) fn rpc_dsp_patch(&mut self, p: &Params) -> RpcResult {
        let text = match (p.opt_str("text")?, p.opt_str("file")?) {
            (Some(text), _) => text.to_string(),
            (None, Some(file)) => {
                std::fs::read_to_string(file).map_err(|e| RpcError::io(format!("{file}: {e}")))?
            }
            _ => return Err(RpcError::bad_params("dsp.patch needs text or file")),
        };
        let patch = DspPatch::parse(&text).map_err(RpcError::bad_params)?;
        if let (Some(base), Some(loaded)) = (&patch.base_sha256, &self.engine.loaded)
            && *base != loaded.base_sha
            && !base.bytes().all(|b| b == b'0')
        {
            return Err(RpcError::new(
                code::FIRMWARE_REJECTED,
                "the patch's BASE is not the running firmware",
            ));
        }
        let started = Instant::now();
        let injected = self.with_runtime(|r| {
            r.inject_dsp_patch(patch)
                .map_err(|e| RpcError::new(code::AUDIO_UNAVAILABLE, e))
        })?;
        Ok(json!({"injected": injected, "seconds": started.elapsed().as_secs_f64()}))
    }
}

#[cfg(test)]
mod tests;
