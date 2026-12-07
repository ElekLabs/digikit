//! `checkpoint` requests: the parameters and the busy checks. The engine steps to the quiet point and publishes the pair
//! (`digi-engine`, `engine/checkpoint.rs`).

use super::*;

impl Controller {
    /// `checkpoint {within_s?, card?}`: step up to `within_s` emulated seconds (default 10) to a quiet point, then save the pair.
    #[cfg(feature = "sharc")]
    pub(super) fn rpc_checkpoint(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        if self.engine.job_running() || self.engine.patch_booting() || self.card_job.is_some() {
            return Err(self.busy("a checkpoint"));
        }
        if p.opt_bool("immediate")?.unwrap_or(false) {
            return self.checkpoint_immediate(p).map(Some);
        }
        let within = p.opt_f64("within_s")?.unwrap_or(engine::DEFAULT_WITHIN_S);
        if !(0.0..=3600.0).contains(&within) {
            return Err(RpcError::bad_params("within_s is 0 to 3600"));
        }
        let card = p.opt_str("card")?.map(PathBuf::from);
        self.start_job(reply, |engine| {
            engine.start_checkpoint(card.as_deref(), within)
        })?;
        Ok(None)
    }

    #[cfg(not(feature = "sharc"))]
    pub(super) fn rpc_checkpoint(
        &mut self,
        _p: &Params,
        _reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        Err(RpcError::new(
            code::AUDIO_UNAVAILABLE,
            "this build has no coupled audio",
        ))
    }

    /// `checkpoint {immediate: true, export_dir?}`: the pair's digests at this instant, without stepping, publishing or touching
    /// the card files (the round-trip proof: save right after a restore and compare with the checkpoint's `digests`). It fails
    /// when the machine is not at a point `save_state` accepts. `export_dir` also writes the two files there.
    #[cfg(feature = "sharc")]
    fn checkpoint_immediate(&mut self, p: &Params) -> RpcResult {
        if self.engine.job_running() || self.engine.patch_booting() || self.card_job.is_some() {
            return Err(self.busy(""));
        }
        let export = p.opt_str("export_dir")?.map(PathBuf::from);
        let now = self.engine.pair_now()?;
        let (cf, dsp) = (&now.cf, &now.dsp);
        if let Some(dir) = export {
            std::fs::create_dir_all(&dir)
                .map_err(|e| RpcError::io(format!("{}: {e}", dir.display())))?;
            for (name, bytes) in [("digi-audio-m5.snap.dsp", dsp), ("digi-audio-m5.snap", cf)] {
                std::fs::write(dir.join(name), bytes)
                    .map_err(|e| RpcError::io(format!("{}: {e}", dir.join(name).display())))?;
            }
        }
        Ok(json!({
            "icount": now.icount, "frames": now.frames,
            "cf_bytes": cf.len(), "dsp_bytes": dsp.len(), "digests": engine::digests(cf, dsp),
        }))
    }
}
