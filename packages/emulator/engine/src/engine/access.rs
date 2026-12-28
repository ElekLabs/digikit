//! What the plumbing asks of the engine about the session, and the few changes it makes to it between runtimes.

use super::*;

impl Engine {
    /// The firmware that is loaded, read only.
    pub fn loaded(&self) -> Option<&Loaded> {
        self.loaded.as_ref()
    }

    /// The image of the card the runtime is on.
    pub fn card_image(&self) -> Option<&Path> {
        self.loaded.as_ref().and_then(|l| l.card.as_deref())
    }

    /// The short id of the loaded device (`dt2`, `dn2`).
    pub fn loaded_device(&self) -> Option<&'static str> {
        let loaded = self.loaded.as_ref()?;
        runtime_patch::device_short(&loaded.current)
            .or_else(|| loaded.base.as_deref().and_then(runtime_patch::device_short))
    }

    pub fn has_runtime(&self) -> bool {
        self.runtime.is_some()
    }

    /// Whether the firmware has reached ready, or `None` without a runtime.
    pub fn ready(&mut self) -> Option<bool> {
        self.runtime.as_mut().map(|r| r.status().ready)
    }

    /// The instructions the runtime has run, or `None` without one.
    pub fn icount(&self) -> Option<u64> {
        self.runtime.as_ref().map(|r| r.icount())
    }

    /// Emulated milliseconds the runtime has run (instructions at its base rate), or `None` without one: the clock of the host's
    /// quiet periods, so that they follow the guest and not the wall clock.
    pub fn emulated_ms(&self) -> Option<u64> {
        self.runtime
            .as_ref()
            .map(|r| r.icount() / (r.cf_ips() / 1000).max(1))
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Whether a stepping job runs.
    pub fn job_running(&self) -> bool {
        self.job.is_some()
    }

    /// The stepping job as `(label, seconds run)`.
    pub fn job_info(&self) -> Option<(&'static str, f64)> {
        self.job
            .as_ref()
            .map(|j| (j.label, j.started.elapsed().as_secs_f64()))
    }

    /// Whether the guest asked for a soft reset that waits for the run loop.
    pub fn reset_pending(&self) -> bool {
        self.reset_pending
    }

    /// A pending reset that nothing in the way of: take it.
    pub fn take_reset_due(&mut self) -> bool {
        let due = self.reset_pending && self.job.is_none() && !self.patch_booting();
        if due {
            self.reset_pending = false;
        }
        due
    }

    /// Whether the run loop should advance the guest by a chunk now (`card_or_boot`: a worker thread has the floor; a sleeping idle gate
    /// stops the guest the way a pause does).
    pub fn wants_chunk(&self, card_or_boot: bool) -> bool {
        self.runtime.is_some()
            && (self.job.is_some()
                || (self.mode == Mode::Free && !card_or_boot && !self.idle.asleep()))
    }

    /// Whether free running should wait for a command instead of stepping: the audio queue is at its target, or (no audio) the guest is
    /// ahead of the wall clock.
    pub fn free_run_ahead(&mut self) -> bool {
        self.job.is_none()
            && (self.runtime.as_ref().is_some_and(Runtime::audio_ahead)
                || self.must_wait_for_clock())
    }

    /// Whether the audio-less step jobs a request names can run: frames and `audio_s` need a DSP audio session.
    pub fn until_supported(&self, until: &Until) -> EngineResult<()> {
        if matches!(until, Until::Frames(_))
            && !self.runtime.as_ref().is_some_and(Runtime::has_audio)
        {
            return Err(EngineError::new(
                ErrorKind::AudioUnavailable,
                "frames and audio_s need a DSP audio session",
            ));
        }
        Ok(())
    }

    /// The label of the stepping job that runs.
    pub fn job_label(&self) -> Option<&'static str> {
        self.job.as_ref().map(|j| j.label)
    }

    /// The runtime and firmware go away (the webview stopped the session).
    pub fn unload(&mut self) {
        self.runtime = None;
        self.loaded = None;
    }

    /// The runtime goes away (the daemon quits).
    pub fn drop_runtime(&mut self) {
        self.runtime = None;
    }

    /// The first snapshot of the startup firmware, for the webview's first `Startup` command.
    pub fn set_startup_snapshot(&mut self, snapshot: Option<Snapshot>) {
        self.startup_snapshot = snapshot;
    }

    pub fn take_startup_snapshot(&mut self) -> Option<Snapshot> {
        self.startup_snapshot.take()
    }

    /// The webview loaded `bytes` as stock on `runtime`, built on the card read through `error`.
    pub fn install_stock_from_ui(
        &mut self,
        bytes: Vec<u8>,
        image: Option<PathBuf>,
        runtime: Runtime,
        error: Option<CardReadError>,
    ) -> Snapshot {
        self.loaded = Some(Loaded::stock(bytes, image));
        // the webview asks for no NO: what a cancelled card or load wanted ends here
        self.want_auto_no(false);
        self.install(runtime, error);
        let snapshot = self.runtime.as_mut().expect("new runtime").snapshot();
        self.startup_snapshot = Some(snapshot.clone());
        snapshot
    }

    /// The webview restarted from the base firmware `bytes`: `runtime` replaces the running one.
    pub fn install_restart_from_ui(
        &mut self,
        bytes: Vec<u8>,
        runtime: Runtime,
        error: Option<CardReadError>,
    ) -> Snapshot {
        self.loaded = self.loaded.take().map(|mut l| {
            if l.current[..] != bytes[..] {
                l.runtime_info = patch_runtime_info(&bytes);
            }
            l.current = HashedImage::new(bytes);
            l.current_analysis = None;
            l
        });
        self.want_auto_no(false);
        self.install(runtime, error);
        self.runtime.as_mut().expect("restarted runtime").snapshot()
    }
}
