//! A checkpoint: stepping the coupled pair to a quiet point, taking its state there and publishing it as the pair the next load of the
//! card restores in about a second instead of a cold boot.
//!
//! The job steps the runtime in chunks until nothing is in flight: no DSPI1 interrupt pending, no MIDI DIN byte on the wire
//! (`Emulator::snapshot_blocker`) and link port 0 (the DT2 sample loader) quiet for `QUIET_FRAMES` DSP frames, as the cold boot's
//! ready point requires. Then, at that one instant, it commits the frames in flight, saves the ColdFire state with the card's write
//! overlay, and exports the DSP state with its `DT2DSP01` sidecar (`publish.rs`).
//!
//! The pair is published under the key the next load computes. That key hashes the card's identity as the files say it
//! (`card_identity`), so the checkpoint writes those files first: the merged `overlay.bin` and `resume.key`, a token of the saved
//! state. The key follows content only (`card.key` text, overlay digest, card length, session marker, token), never the time a
//! file was written; a card with no `card.key` falls back to its path and mtime and misses elsewhere (never restores a wrong state).
//! The token keeps a checkpoint from replacing the ready pair of the same card, and a later card change (overlay, `card.key`) or
//! a removed `resume.key` misses and cold boots.

use super::*;

mod publish;

pub use publish::digests;

/// Emulated seconds a checkpoint may wait for a quiet point.
pub const DEFAULT_WITHIN_S: f64 = 10.0;

/// The pair at a quiet point: its state and what the plumbing needs to publish it.
pub struct CheckpointState {
    /// The ColdFire snapshot and the DSP sidecar.
    pub cf: Vec<u8>,
    pub dsp: Vec<u8>,
    /// The card's writes over its image.
    pub overlay: Vec<emmc_card::CardOverlaySector>,
    pub image: PathBuf,
    /// What the key of the load's ready pair came from, besides the card.
    pub pair: PairInputs,
    /// The SHA-256 of the stock firmware the pair belongs to.
    pub base_sha: String,
    pub icount: u64,
    /// Instructions the checkpoint waited for its quiet point.
    pub waited: u64,
}

/// The pair's digests at one instant, without a card.
pub struct PairNow {
    pub cf: Vec<u8>,
    pub dsp: Vec<u8>,
    pub icount: u64,
    pub frames: u64,
}

impl Engine {
    /// Start a `checkpoint` job: step up to `within_s` emulated seconds to a quiet point. `card` is the card the request expects.
    pub fn start_checkpoint(&mut self, card: Option<&Path>, within_s: f64) -> EngineResult<Ticket> {
        let loaded = self.loaded.as_ref().ok_or_else(EngineError::no_firmware)?;
        if let Some(expected) = card
            && loaded.card.as_deref() != Some(expected)
        {
            return Err(EngineError::new(
                ErrorKind::StaleSession,
                "the card is no longer mounted",
            ));
        }
        if loaded.card.is_none() {
            return Err(EngineError::bad_params(
                "a checkpoint needs a card image to resume on",
            ));
        }
        if loaded.pair.is_none() {
            return Err(EngineError::new(
                ErrorKind::AudioUnavailable,
                "this runtime was not installed from a coupled patched load: no ready-pair key to publish under",
            ));
        }
        if self.overlay_set_aside {
            return Err(EngineError::new(
                ErrorKind::Busy,
                "the saved overlay was set aside (card.reset_overlay): the runtime still holds its sectors, which a checkpoint would bring back",
            ));
        }
        let runtime = self.runtime.as_mut().ok_or_else(EngineError::no_firmware)?;
        if runtime.companion_kind().as_str() != "sharc" {
            return Err(EngineError::new(
                ErrorKind::AudioUnavailable,
                "a checkpoint saves a coupled pair: no DSP audio session",
            ));
        }
        if !runtime.status().ready {
            return Err(EngineError::new(
                ErrorKind::Busy,
                "wait for the firmware to finish booting before a checkpoint",
            ));
        }
        let icount = runtime.icount();
        let span = (within_s * runtime.cf_ips() as f64) as u64;
        let job = CheckpointJob {
            quiet: Quiet::default(),
            end_icount: icount.saturating_add(span),
            started_icount: icount,
            waiting_on: "the link has not been observed yet",
        };
        Ok(self.start_job(JobKind::Checkpoint(job), None, json!({}), "checkpoint"))
    }

    /// Before each chunk of a checkpoint job: the pair's state when it is at a quiet point, a failure when none came in time, else
    /// `None` and the job steps on.
    pub(super) fn checkpoint_progress(&mut self) -> Option<JobProgress> {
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
            return Some(JobProgress::Done(Err(EngineError::new(
                ErrorKind::Busy,
                blocker,
            ))));
        }
        job.waiting_on = match (transient, link_quiet) {
            (Some(blocker), _) => blocker,
            (None, false) => "DSP link port 0 is not quiet",
            (None, true) => "",
        };
        if job.waiting_on.is_empty() {
            let waited = runtime.icount() - job.started_icount;
            return Some(match self.checkpoint_state(waited) {
                Ok(state) => JobProgress::Checkpoint(Box::new(state)),
                Err(error) => JobProgress::Done(Err(error)),
            });
        }
        if runtime.icount() >= job.end_icount {
            return Some(JobProgress::Done(Err(EngineError::new(
                ErrorKind::Timeout,
                format!("no quiet point within the bound: {}", job.waiting_on),
            ))));
        }
        None
    }

    /// The pair now, with the card's writes and what the plumbing publishes it under.
    fn checkpoint_state(&mut self, waited: u64) -> EngineResult<CheckpointState> {
        let loaded = self.loaded.as_ref().ok_or_else(EngineError::no_firmware)?;
        let image = loaded.card.clone().ok_or_else(EngineError::no_firmware)?;
        let pair = loaded.pair.clone().ok_or_else(EngineError::no_firmware)?;
        let base_sha = loaded.base_sha.clone();
        let runtime = self.runtime.as_mut().ok_or_else(EngineError::no_firmware)?;
        let (cf, dsp) = runtime
            .checkpoint_state()
            .map_err(|e| EngineError::guest_fault(format!("checkpoint: {e}")))?;
        Ok(CheckpointState {
            cf,
            dsp,
            overlay: runtime.card_overlay(),
            image,
            pair,
            base_sha,
            icount: runtime.icount(),
            waited,
        })
    }

    /// The pair's state at this instant, without stepping (it fails when the machine is not at a point `save_state` accepts).
    pub fn pair_now(&mut self) -> EngineResult<PairNow> {
        let runtime = self.runtime.as_mut().ok_or_else(EngineError::no_firmware)?;
        let (cf, dsp) = runtime
            .checkpoint_state()
            .map_err(|e| EngineError::guest_fault(format!("checkpoint: {e}")))?;
        Ok(PairNow {
            cf,
            dsp,
            icount: runtime.icount(),
            frames: runtime.frames_sent(),
        })
    }
}
