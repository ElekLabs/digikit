//! `firmware.load`: the largest image it takes.

use super::*;

pub const MAX_SYX: usize = 32 * 1024 * 1024;

impl Controller {
    // split: phase 2
    pub(super) fn rpc_restart(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let Some(loaded) = self.engine.loaded.as_ref() else {
            return no_firmware();
        };
        // The card stays when the user chose it; a card built from the device's folder is built again from the folder as it is now
        // (a folder chosen in the Card panel applies here).
        let own = self.folder_state.auto_card_image();
        let params = json!({
            "bytes": true, "force": true, "start": "auto", "restart": true,
            "auto_no": p.opt_bool("auto_no")?.unwrap_or(false),
            "card": loaded.card.as_ref().filter(|c| Some(*c) != own).map(|c| c.display().to_string()),
        });
        let current = loaded.current.clone();
        self.firmware_load(&Params(&params), current, reply)
    }

    // split: phase 2
    pub(super) fn rpc_firmware_load(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let path = p.str("syx")?;
        let bytes = std::fs::read(path).map_err(|e| RpcError::io(format!("{path}: {e}")))?;
        if let Some(expected) = p.opt_str("source_sha256")?
            && firmware::sha256_hex(&bytes) != expected
        {
            return Err(RpcError::new(
                code::FIRMWARE_REJECTED,
                "the selected firmware differs from the saved session",
            ));
        }
        self.firmware_load(p, bytes, reply)
    }

    /// `firmware.load`: decide how to get from the running firmware to `bytes`
    /// (see the design's "Firmware injection"), do it, and report.
    /// Loads firmware. The load reads the DSP choice from `self.engine.dsp`, so a `dsp` parameter is applied first and put back when the
    /// load fails: a rejected image must not change the choice of the running firmware.
    // split: phase 2
    pub(super) fn firmware_load(
        &mut self,
        p: &Params,
        bytes: Vec<u8>,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let before = self.engine.dsp;
        let result = self.firmware_load_inner(p, bytes, reply);
        if result.is_err() {
            self.engine.dsp = before;
        } else {
            self.engine.flash_boot = None;
        }
        result
    }
}

mod inner;

#[cfg(test)]
mod tests;
