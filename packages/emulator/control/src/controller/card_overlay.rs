//! The saved card overlay requests.

use super::*;

impl Controller {
    /// `card.reset_overlay`: rename the loaded card's `overlay.bin` to `overlay.bin.set-aside-<ms>` (never deleted). The running
    /// session then saves and exports nothing at quit; reload the firmware to boot on the card without the overlay.
    /// Returns `{overlay, set_aside}` (`set_aside` is null when the card has no overlay).
    pub(super) fn rpc_card_reset_overlay(&mut self) -> RpcResult {
        if self.engine.job.is_some() || self.card_job.is_some() || self.engine.patch_booting() {
            return Err(self.busy(""));
        }
        let image = self
            .engine
            .loaded
            .as_ref()
            .and_then(|l| l.card.clone())
            .ok_or_else(|| RpcError::bad_params("no card is loaded"))?;
        if cards::private_card(&image).is_some() {
            return Err(RpcError::bad_params(
                "use Revert to last save to reset a Workbench session card",
            ));
        }
        let overlay = overlay_path(&image);
        let aside = set_aside_overlay(&image)
            .map_err(|e| RpcError::io(format!("could not set {} aside: {e}", overlay.display())))?;
        if aside.is_some() {
            self.overlay_set_aside = true;
        }
        Ok(json!({
            "overlay": overlay.display().to_string(),
            "set_aside": aside.map(|p| p.display().to_string()),
        }))
    }

    /// `card.overlay {path}`: write the guest's writes to the card as a sparse file: per touched sector
    /// `u64 le sector, [u8; 64] mask (bit i of byte i/8 names data byte i), [u8; 512] data`. Applied over the card's
    /// base image it gives the card the guest sees (`tools/emulator/card_overlay.py`).
    pub(super) fn rpc_card_overlay(&mut self, p: &Params) -> RpcResult {
        let path = p.str("path")?.to_string();
        if let Some(expected) = p.opt_str("card")?
            && (self.engine.loaded.as_ref().and_then(|l| l.card.as_deref())
                != Some(Path::new(expected))
                || self.engine.reset_pending
                || self.engine.patch_booting()
                || self.card_job.is_some()
                || self.engine.job.is_some())
        {
            return Err(RpcError::new(
                code::STALE_SESSION,
                "the card is no longer mounted and idle",
            ));
        }
        let require_ready = p.opt_bool("require_ready")?.unwrap_or(false);
        let (sectors, writes) = self.with_runtime(|r| {
            if require_ready && !r.status().ready {
                return Err(RpcError::new(
                    code::BUSY,
                    "wait for the emulator to finish booting before saving its card",
                ));
            }
            Ok((r.card_overlay(), r.card_write_count()))
        })?;
        let mut out = Vec::with_capacity(sectors.len() * (8 + 64 + 512));
        for s in &sectors {
            out.extend_from_slice(&s.sector.to_le_bytes());
            out.extend_from_slice(&s.written);
            out.extend_from_slice(&s.data);
        }
        std::fs::write(&path, &out).map_err(|e| RpcError::io(format!("{path}: {e}")))?;
        Ok(json!({
            "path": path, "sectors": sectors.len(), "writes": writes,
            "base_sha256": self.engine.loaded.as_ref().map(|l| &l.base_sha),
            "syx_sha256": self.engine.loaded.as_ref().map(|l| firmware::sha256_hex(&l.current)),
            "dsp_enabled": self.engine.dsp,
        }))
    }
}
