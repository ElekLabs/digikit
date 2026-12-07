//! `checkpoint`: save the running coupled pair (ColdFire and SHARC) at a quiet point, so the next `firmware.load` of the same card
//! restores it in about a second instead of a cold boot.
//!
//! The job steps the runtime in chunks until nothing is in flight: no DSPI1 interrupt pending, no MIDI DIN byte on the wire
//! (`Emulator::snapshot_blocker`) and link port 0 (the DT2 sample loader) quiet for `QUIET_FRAMES` DSP frames, as the cold boot's
//! ready point requires. Then, at that one instant, it commits the frames in flight, saves the ColdFire state with the card's
//! write overlay, and exports the DSP state with its `DT2DSP01` sidecar.
//!
//! The pair is published under the key the next load computes. That key hashes the card's identity as the files say it
//! (`card_identity`), so the checkpoint writes those files first: the merged `overlay.bin` and `resume.key`, a token of the saved
//! state. The key follows content only (`card.key` text, overlay digest, card length, session marker, token), never the time a
//! file was written; a card with no `card.key` falls back to its path and mtime and misses elsewhere (never restores a wrong state).
//! The token keeps a checkpoint from replacing the ready pair of the same card, and a later card change (overlay, `card.key`) or
//! a removed `resume.key` misses and cold boots.

use super::*;

mod resume;
pub(super) use crate::cards::RESUME_KEY;
#[cfg_attr(not(feature = "sharc"), allow(unused_imports))]
pub(super) use resume::{MARKER, marker_bytes, plan_resume};
/// The token a card names its checkpoint by (`resume.key` next to the image), when it has one.
pub(super) fn resume_token(card: &Path) -> Option<String> {
    let text = std::fs::read_to_string(card.with_file_name(RESUME_KEY)).ok()?;
    let token = text.trim();
    (!token.is_empty()).then(|| token.to_string())
}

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
            "cf_bytes": cf.len(), "dsp_bytes": dsp.len(), "digests": digests(cf, dsp),
        }))
    }

    /// The pair at its quiet point: card overlay, identity files, publish. Names every file; the engine only says what the state is.
    #[cfg(feature = "sharc")]
    pub(super) fn checkpoint_publish(&mut self, state: engine::CheckpointState) -> RpcResult {
        use sha2::{Digest, Sha256};
        let started = Instant::now();
        let engine::CheckpointState {
            cf,
            dsp,
            overlay,
            image,
            pair,
            base_sha: loaded_base,
            icount,
            waited,
        } = state;
        let root = self.snapshot_root();
        let sectors = overlay.len();
        let waited_instructions = waited;
        let io = |what: &Path, e: std::io::Error| RpcError::io(format!("{}: {e}", what.display()));

        // stage the pair, DSP first (a snapshot without its sidecar is unusable; the snapshot marks the pair complete)
        let stem_name = image
            .parent()
            .and_then(Path::file_name)
            .map_or_else(|| "card".to_string(), |n| n.to_string_lossy().into_owned());
        let tmp = root.join(pair_staging_name(&stem_name));
        std::fs::create_dir_all(&tmp).map_err(|e| io(&tmp, e))?;
        let staged = (|| {
            for (name, bytes) in [
                ("digi-audio-m5.snap.dsp", &dsp),
                ("digi-audio-m5.snap", &cf),
            ] {
                std::fs::write(tmp.join(name), bytes).map_err(|e| io(&tmp.join(name), e))?;
            }
            Ok::<_, RpcError>(())
        })();
        if let Err(e) = staged {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(e);
        }

        // the card as the next load finds it: the overlay merged over the saved one, then the token of this state
        let identity_files = (|| {
            if !overlay.is_empty() {
                let path = overlay_path(&image);
                let merged = merge_overlay(std::fs::read(&path).ok(), overlay);
                write_whole(&path, &plusdrive_format::encode_overlay(&merged))
                    .map_err(|e| io(&path, e))?;
            }
            // A workspace mount is a used card from here on: its remount (with this overlay) writes "used", and the key hashes the marker.
            let marker = image.with_file_name(crate::cards::PRIVATE_CARD_MARKER);
            if marker.is_file() {
                write_whole(&marker, b"used").map_err(|e| io(&marker, e))?;
            }
            let token = format!(
                "{:x}",
                Sha256::new()
                    .chain_update(&cf)
                    .chain_update(&dsp)
                    .finalize()
            );
            let path = image.with_file_name(RESUME_KEY);
            write_whole(&path, token[..32].as_bytes()).map_err(|e| io(&path, e))?;
            // what a later load reads to tell this entry from a ready pair, and to say why it missed
            let main = &pair.main_sha;
            let core = sharc_core_identity(&loaded_base);
            let at = tmp.join(MARKER);
            std::fs::write(&at, marker_bytes(&token[..32], main, &core)).map_err(|e| io(&at, e))?;
            Ok::<_, RpcError>(token[..32].to_string())
        })();
        let token = match identity_files {
            Ok(token) => token,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&tmp);
                return Err(e);
            }
        };

        let stem = patched_pair_key(
            &pair.main_sha,
            &pair.image,
            &pair.cold_state,
            Some(&image),
            &pair.stable_extra,
            pair.deliver_exceptions,
            &pair.initial_buttons,
        )
        .map_err(|e| {
            let _ = std::fs::remove_dir_all(&tmp);
            RpcError::io(e)
        })?;
        let dir = root.join(&stem);
        let published = publish_pair(&tmp, &dir)
            .map_err(|e| RpcError::io(format!("publish {}: {e}", dir.display())))?;
        // the same state saved twice is one entry: the second save is a use of it, so the store's LRU keeps it
        SnapshotStore::used(&dir);
        SnapshotStore::from_env(&root).evict_except(&dir);
        // as `state.save`: a run that goes on and one that restores this pair count `elapsed` the same way
        self.engine.rebase_clock();
        Ok(json!({
            "key": stem, "dir": dir.display().to_string(), "published": published, "resume": token,
            "main": pair.main_sha, "core": sharc_core_identity(&loaded_base),
            "cf_bytes": cf.len(), "dsp_bytes": dsp.len(), "overlay_sectors": sectors,
            "digests": digests(&cf, &dsp),
            "icount": icount, "waited_instructions": waited_instructions,
            "save_seconds": started.elapsed().as_secs_f64(),
        }))
    }
}

/// SHA-256 of the pair's parts: the ColdFire snapshot, the DSP sidecar whole, and the sidecar's engine state alone (after its
/// 24-byte header of magic, clock and instruction count, which the header fields below report).
#[cfg(feature = "sharc")]
fn digests(cf: &[u8], dsp: &[u8]) -> Value {
    use sha2::{Digest, Sha256};
    let hex = |b: &[u8]| format!("{:x}", Sha256::digest(b));
    let field = |at: usize| {
        dsp.get(at..at + 8)
            .map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()))
    };
    json!({
        "cf": hex(cf), "dsp": hex(dsp), "dsp_state": hex(dsp.get(24..).unwrap_or_default()),
        "dsp_clock": field(8), "dsp_instructions": field(16),
    })
}

/// Write `bytes` to `path` whole: a `.part` file, then a rename.
#[cfg(feature = "sharc")]
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut partial = path.as_os_str().to_owned();
    partial.push(".part");
    let partial = PathBuf::from(partial);
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, path)
}

#[cfg(test)]
mod tests;
