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

/// DSP frames link port 0 stays unchanged before the save (the cold boot's `QUIET_FRAMES`).
const QUIET_FRAMES: u64 = 400;
/// Emulated seconds a checkpoint may wait for a quiet point.
const DEFAULT_WITHIN_S: f64 = 10.0;

/// The link-quiet test: port 0 has nothing pending and has not changed for `QUIET_FRAMES` frames.
#[derive(Debug, Default)]
#[cfg_attr(not(feature = "sharc"), allow(dead_code))]
pub(super) struct Quiet {
    last: Option<(u64, u32)>,
    changed_at: u64,
}

#[cfg_attr(not(feature = "sharc"), allow(dead_code))]
impl Quiet {
    /// Observe the link after a chunk; true when it has been quiet long enough.
    pub(super) fn observe(&mut self, lp0_units: u64, lp0_pending: u32, frames: u64) -> bool {
        let now = (lp0_units, lp0_pending);
        if self.last != Some(now) {
            self.last = Some(now);
            self.changed_at = frames;
        }
        lp0_pending == 0 && frames >= self.changed_at + QUIET_FRAMES
    }
}

#[cfg_attr(not(feature = "sharc"), allow(dead_code))]
pub(super) struct CheckpointJob {
    quiet: Quiet,
    end_icount: u64,
    started_icount: u64,
    /// Why the last chunk was not a quiet point, for the timeout error.
    waiting_on: &'static str,
}

impl CheckpointJob {
    /// The instructions the next chunk may run.
    pub(super) fn budget(&self, icount: u64) -> u64 {
        self.end_icount.saturating_sub(icount).max(1)
    }
}

impl Actor {
    /// `checkpoint {within_s?, card?}`: step up to `within_s` emulated seconds (default 10) to a quiet point, then save the pair.
    #[cfg(feature = "sharc")]
    pub(super) fn rpc_checkpoint(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        if self.job.is_some() || self.patch_job.is_some() || self.card_job.is_some() {
            return Err(RpcError::new(
                code::BUSY,
                "a job is running; wait for it before a checkpoint",
            ));
        }
        if p.opt_bool("immediate")?.unwrap_or(false) {
            return self.checkpoint_immediate(p).map(Some);
        }
        let within = p.opt_f64("within_s")?.unwrap_or(DEFAULT_WITHIN_S);
        if !(0.0..=3600.0).contains(&within) {
            return Err(RpcError::bad_params("within_s is 0 to 3600"));
        }
        let loaded = self.loaded.as_ref().ok_or_else(RpcError::no_firmware)?;
        if let Some(expected) = p.opt_str("card")?
            && loaded.card.as_deref() != Some(Path::new(expected))
        {
            return Err(RpcError::new(
                code::STALE_SESSION,
                "the card is no longer mounted",
            ));
        }
        if loaded.card.is_none() {
            return Err(RpcError::bad_params(
                "a checkpoint needs a card image to resume on",
            ));
        }
        if loaded.pair.is_none() {
            return Err(RpcError::new(
                code::AUDIO_UNAVAILABLE,
                "this runtime was not installed from a coupled patched load: no ready-pair key to publish under",
            ));
        }
        if self.overlay_set_aside {
            return Err(RpcError::new(
                code::BUSY,
                "the saved overlay was set aside (card.reset_overlay): the runtime still holds its sectors, which a checkpoint would bring back",
            ));
        }
        let runtime = self.runtime.as_mut().ok_or_else(RpcError::no_firmware)?;
        if runtime.companion_kind().as_str() != "sharc" {
            return Err(RpcError::new(
                code::AUDIO_UNAVAILABLE,
                "a checkpoint saves a coupled pair: no DSP audio session",
            ));
        }
        if !runtime.status().ready {
            return Err(RpcError::new(
                code::BUSY,
                "wait for the firmware to finish booting before a checkpoint",
            ));
        }
        let icount = runtime.icount();
        let span = (within * runtime.cf_ips() as f64) as u64;
        let job = CheckpointJob {
            quiet: Quiet::default(),
            end_icount: icount.saturating_add(span),
            started_icount: icount,
            waiting_on: "the link has not been observed yet",
        };
        self.start_job(
            JobKind::Checkpoint(job),
            reply,
            None,
            json!({}),
            "checkpoint",
        )?;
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

    /// Before each chunk of a checkpoint job: save when the pair is at a quiet point, fail when none came in time, else step on.
    pub(super) fn checkpoint_progress(&mut self) -> Option<RpcResult> {
        #[cfg(feature = "sharc")]
        {
            let Some(JobKind::Checkpoint(job)) = self.job.as_mut().map(|j| &mut j.kind) else {
                return None;
            };
            let runtime = self.runtime.as_mut()?;
            let probe = runtime.link_probe()?;
            let link_quiet = job
                .quiet
                .observe(probe.lp0_units, probe.lp0_pending, probe.frames);
            let transient = runtime.snapshot_blocker();
            if let Some(blocker) = transient
                && !runtime.snapshot_blocker_transient()
            {
                return Some(Err(RpcError::new(code::BUSY, blocker)));
            }
            job.waiting_on = match (transient, link_quiet) {
                (Some(blocker), _) => blocker,
                (None, false) => "DSP link port 0 is not quiet",
                (None, true) => "",
            };
            if job.waiting_on.is_empty() {
                let waited = runtime.icount() - job.started_icount;
                return Some(self.checkpoint_save(waited));
            }
            if runtime.icount() >= job.end_icount {
                return Some(Err(RpcError::new(
                    code::TIMEOUT,
                    format!("no quiet point within the bound: {}", job.waiting_on),
                )));
            }
            None
        }
        #[cfg(not(feature = "sharc"))]
        None
    }

    /// `checkpoint {immediate: true, export_dir?}`: the pair's digests at this instant, without stepping, publishing or touching
    /// the card files (the round-trip proof: save right after a restore and compare with the checkpoint's `digests`). It fails
    /// when the machine is not at a point `save_state` accepts. `export_dir` also writes the two files there.
    #[cfg(feature = "sharc")]
    fn checkpoint_immediate(&mut self, p: &Params) -> RpcResult {
        if self.job.is_some() || self.patch_job.is_some() || self.card_job.is_some() {
            return Err(RpcError::new(code::BUSY, "a job is running"));
        }
        let export = p.opt_str("export_dir")?.map(PathBuf::from);
        let runtime = self.runtime.as_mut().ok_or_else(RpcError::no_firmware)?;
        let (cf, dsp) = runtime
            .checkpoint_state()
            .map_err(|e| RpcError::new(code::GUEST_FAULT, format!("checkpoint: {e}")))?;
        if let Some(dir) = export {
            std::fs::create_dir_all(&dir)
                .map_err(|e| RpcError::io(format!("{}: {e}", dir.display())))?;
            for (name, bytes) in [
                ("digi-audio-m5.snap.dsp", &dsp),
                ("digi-audio-m5.snap", &cf),
            ] {
                std::fs::write(dir.join(name), bytes)
                    .map_err(|e| RpcError::io(format!("{}: {e}", dir.join(name).display())))?;
            }
        }
        Ok(json!({
            "icount": runtime.icount(), "frames": runtime.frames_sent(),
            "cf_bytes": cf.len(), "dsp_bytes": dsp.len(), "digests": digests(&cf, &dsp),
        }))
    }

    /// The pair at this instant: state, card overlay, identity files, publish.
    #[cfg(feature = "sharc")]
    fn checkpoint_save(&mut self, waited_instructions: u64) -> RpcResult {
        use sha2::{Digest, Sha256};
        let started = Instant::now();
        let loaded = self.loaded.as_ref().ok_or_else(RpcError::no_firmware)?;
        let image = loaded.card.clone().ok_or_else(RpcError::no_firmware)?;
        let pair = loaded.pair.clone().ok_or_else(RpcError::no_firmware)?;
        let loaded_base = loaded.base_sha.clone();
        let root = self.snapshot_root();
        let runtime = self.runtime.as_mut().ok_or_else(RpcError::no_firmware)?;
        let (cf, dsp) = runtime
            .checkpoint_state()
            .map_err(|e| RpcError::new(code::GUEST_FAULT, format!("checkpoint: {e}")))?;
        let overlay = runtime.card_overlay();
        let sectors = overlay.len();
        let icount = runtime.icount();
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
        if let Some(runtime) = self.runtime.as_mut() {
            // as `state.save`: a run that goes on and one that restores this pair count `elapsed` the same way
            runtime.rebase_clock();
        }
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
