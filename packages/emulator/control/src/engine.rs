//! The guest: the coupled runtime, the firmware session around it, the jobs and scheduled inputs that advance it, and everything a
//! request reads from or writes to it.
//!
//! The engine knows nothing of the control protocol, the event transport or the host's files. It takes typed arguments, returns
//! typed results ([`EngineError`], not RPC errors), reports events through an [`EngineEvents`] sink and tells the plumbing when a
//! job has finished through a [`Ticket`] the plumbing matched to its reply. The plumbing owns request parsing and replies, health
//! observers, profiling switches, device folders, the snapshot store, card files and the checkpoint files. It builds a card and hands
//! the engine its image path (`CardMount`); it reads the card back through `card_view` and `card_write_count`. This module is
//! ready to be lifted into its own crate: it uses nothing of the plumbing, its protocol or its transport.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

use digi_coupled::{
    AudioOptions, CoupledRuntime as Runtime, STEP_CHUNK,
    pcm_observer::PcmSource,
    scenario::{self, Action, Scenario},
};
use elektron_native_boot::Snapshot;
use serde_json::{Value, json};

use crate::{
    firmware::{self, Analysis},
    runtime_patch,
};

mod access;
mod advance;
mod arming;
mod boot_cache;
mod card;
mod card_boot;
mod card_overlay;
#[cfg(feature = "sharc")]
mod checkpoint;
mod checkpoint_job;
mod dsp;
mod env;
mod error;
mod event;
mod flash_boot;
mod frames;
mod held;
mod input;
mod install;
mod installed;
mod job;
mod jobs;
mod load;
mod load_options;
mod loaded;
mod memory;
mod midi_usb;
mod mode;
mod pacing;
mod patch_boot;
mod probes;
mod profile;
mod reload_state;
mod reset;
mod restore;
mod runtime_figures;
mod runtime_report;
mod scenario_run;
mod schedule;
mod status;
mod swap;
#[cfg(test)]
mod testing;

pub(crate) use advance::{Chunk, Stepped, UiStep};
pub(crate) use arming::RuntimeArming;
pub(crate) use boot_cache::BootCache;
pub(crate) use card::CardMount;
pub(crate) use card_boot::boot_card_ready;
pub(crate) use card_overlay::{
    CardOpener, CardReadError, apply_overlay_sectors, saved_overlay_applied,
};
#[cfg(feature = "sharc")]
pub(crate) use checkpoint::{CheckpointState, DEFAULT_WITHIN_S};
pub(crate) use checkpoint_job::CheckpointJob;
#[cfg(feature = "sharc")]
use checkpoint_job::Quiet;
pub(crate) use env::EnvPaths;
pub(crate) use error::{EngineError, EngineResult, ErrorKind};
pub(crate) use event::{CpuReset, EngineEvent, EngineEvents, Stamp};
pub(crate) use flash_boot::FlashBoot;
pub(crate) use held::Held;
pub(crate) use installed::{Installed, InstalledAs};
pub(crate) use job::{BOOT_LIMIT, Job, JobDone, JobKind, Ticket, Until};
pub(crate) use jobs::JobProgress;
pub(crate) use load::{ColdFireLoad, LoadPlan, Start};
pub(crate) use load_options::{AudioChoice, LoadOptions};
pub(crate) use loaded::{Loaded, PairInputs};
pub use mode::Mode;
pub(crate) use pacing::Pacing;
use patch_boot::PatchBoot;
#[cfg(feature = "sharc")]
pub(crate) use patch_boot::{CoupledBoot, dsp_boot_patch};
pub(crate) use patch_boot::{PHASE_COLDFIRE, PHASE_DSP, PatchBooted, PatchInstall, PatchNext};
pub(crate) use reload_state::ReloadState;
pub(crate) use reset::ResetStep;
pub(crate) use runtime_figures::{dsp_halted, frames, sink_underruns};
pub(crate) use runtime_report::load_runtime_report;
use runtime_report::{installed_runtime_info, patch_runtime_info};
pub(crate) use scenario_run::ScenarioRun;
pub(crate) use schedule::Scheduled;
pub(crate) use status::RuntimeStatus;

/// The guest: one runtime at a time, and what belongs to the session that installed it.
///
/// Its state is private: the plumbing reads and changes it through the methods in this module's files.
pub(crate) struct Engine {
    /// Where events go.
    sink: Arc<dyn EngineEvents>,
    paths: EnvPaths,
    /// How the plumbing opens a card image.
    open_card: CardOpener,
    /// The plumbing's switches for each runtime installed.
    arming: Arc<dyn RuntimeArming>,
    runtime: Option<Runtime>,
    /// The first read error of the running card's backing.
    read_error: Option<CardReadError>,
    /// `card.reset_overlay` set the saved overlay aside: this session's card writes are not saved or exported at quit. A new runtime
    /// clears it.
    overlay_set_aside: bool,
    pcm_source: Option<Arc<PcmSource>>,
    /// The audio inputs in force (see `Engine::audio`).
    audio: Option<AudioOptions>,
    /// Raised whenever the runtime is replaced, whoever asked.
    epoch: u64,
    loaded: Option<Loaded>,
    startup_snapshot: Option<Snapshot>,
    scenario_run: Option<ScenarioRun>,
    mode: Mode,
    job: Option<Job>,
    next_ticket: u64,
    schedule: Vec<Scheduled>,
    /// What a control chunk produced that the webview has not seen yet.
    held: Held,
    /// The pacing of a free-running runtime and `Config::playback`.
    pacing: Pacing,
    /// Press NO once the runtime is ready (closes DT2's FILE SYSTEM OK modal).
    auto_no: bool,
    /// `firmware.load {auto_no}`: press NO once the runtime it installs is ready.
    want_auto_no: bool,
    /// The last guest flash that installed the current image. Explicit loads drop the receipt.
    flash_boot: Option<FlashBoot>,
    /// The ready state `dev.reload` restores before it writes module code.
    reload: Option<ReloadState>,
    /// The `runtime.maps` answer for the image with this SHA-256 (the apply that makes it takes about a second).
    maps_cache: Option<(String, Value)>,
    /// The guest wrote SOFTRST to RCM.RCR (`Status::soft_reset`): the boot is restarted when the running job has finished.
    reset_pending: bool,
    /// Soft resets in a row before the boot got ready (a bound for boot loops).
    boot_resets: u32,
    /// The DSP choice in force: false boots ColdFire only, with the responder for a peer CPU.
    dsp: bool,
    /// CPU exceptions run the guest's handler, for every runtime installed from now on.
    deliver_exceptions: bool,
    /// The PC probe, armed in every runtime installed from now on, so it is active from reset.
    pc_probe: Option<elektron_native_boot::PcProbeSpec>,
    /// The RAM range the model keeps across a soft reset, as the guest left it, for the cold boot that follows.
    reset_ram: Option<Vec<u8>>,
    /// The patched boot running on its worker thread.
    patch: Option<PatchBoot>,
    /// The card writes of the run that asked for the reset, for the cold boot that follows (the card keeps its contents).
    reset_overlay: Option<Vec<emmc_card::CardOverlaySector>>,
    /// What the last load installed, until the plumbing has settled it.
    installed: Option<Installed>,
    /// Counts chunks, so the costlier health readings are taken every 16th.
    chunk_tick: u32,
}

impl Engine {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        sink: Arc<dyn EngineEvents>,
        paths: EnvPaths,
        open_card: CardOpener,
        arming: Arc<dyn RuntimeArming>,
        mode: Mode,
        dsp: bool,
        pace_free: bool,
        playback: bool,
        pcm_source: Option<Arc<PcmSource>>,
        audio: Option<AudioOptions>,
        scenario: Option<Scenario>,
    ) -> Self {
        Self {
            sink,
            paths,
            open_card,
            arming,
            runtime: None,
            read_error: None,
            overlay_set_aside: false,
            pcm_source,
            audio,
            epoch: 0,
            loaded: None,
            startup_snapshot: None,
            scenario_run: scenario.map(ScenarioRun::new),
            mode,
            job: None,
            next_ticket: 0,
            schedule: Vec::new(),
            held: Held::default(),
            pacing: Pacing::new(pace_free, playback),
            auto_no: false,
            want_auto_no: false,
            flash_boot: None,
            reload: None,
            maps_cache: None,
            reset_pending: false,
            boot_resets: 0,
            dsp,
            deliver_exceptions: false,
            pc_probe: None,
            reset_ram: None,
            patch: None,
            reset_overlay: None,
            installed: None,
            chunk_tick: 0,
        }
    }

    pub(crate) fn paths(&self) -> &EnvPaths {
        &self.paths
    }

    /// The runtime, or the refusal when none is loaded.
    pub(crate) fn with_runtime<T>(
        &mut self,
        action: impl FnOnce(&mut Runtime) -> EngineResult<T>,
    ) -> EngineResult<T> {
        match self.runtime.as_mut() {
            Some(runtime) => action(runtime),
            None => Err(EngineError::no_firmware()),
        }
    }

    /// Change who advances the guest; the previous mode.
    pub(crate) fn set_mode(&mut self, mode: Mode) -> Mode {
        let previous = std::mem::replace(&mut self.mode, mode);
        self.emit(EngineEvent::Mode { mode: mode.name() });
        previous
    }

    /// The ColdFire state of the ready runtime (registers, RAM, peripherals, the card's write overlay) as snapshot bytes.
    pub(crate) fn save_state(&mut self) -> EngineResult<Vec<u8>> {
        let runtime = self.runtime.as_mut().ok_or_else(EngineError::no_firmware)?;
        runtime
            .save_state()
            .map_err(|e| EngineError::guest_fault(format!("snapshot: {e}")))
    }

    /// Restart the scenario clock, as after a cold boot that reached ready.
    pub(crate) fn rebase_clock(&mut self) {
        if let Some(runtime) = self.runtime.as_mut() {
            runtime.rebase_clock();
        }
    }

    /// Where the guest is now, for the events and replies that carry it.
    pub(crate) fn stamp(&self) -> Stamp {
        let (icount, elapsed) = self
            .runtime
            .as_ref()
            .map_or((0, 0), |r| (r.icount(), r.elapsed_emulated()));
        Stamp {
            epoch: self.epoch,
            icount,
            elapsed,
        }
    }

    /// Report an event, stamped with the guest's position now.
    pub(crate) fn emit(&self, event: EngineEvent) {
        self.sink.emit(self.stamp(), event);
    }
}
