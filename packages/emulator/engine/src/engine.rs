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
    AudioOptions, CoupledRuntime as Runtime, DspMode, STEP_CHUNK,
    pcm_observer::PcmSource,
    scenario::{self, Action, Scenario},
};
use elektron_native_boot::Snapshot;
use serde_json::{Value, json};

use crate::{
    HashedImage, LoadOffers, cards,
    firmware::{self, Analysis},
    resume::ImportPair,
    runtime_patch,
};
#[cfg(feature = "sharc")]
use crate::{
    overlay::overlay_digest,
    pair_key::{patched_pair_key, sharc_core_identity},
    resume::plan_resume,
};

mod access;
mod advance;
mod arming;
mod audio_inputs;
mod boot_cache;
mod card;
mod card_boot;
mod card_build;
mod card_overlay;
#[cfg(feature = "sharc")]
mod checkpoint;
mod checkpoint_job;
mod coverage;
pub use coverage::CoverageDump;
mod dev_reload;
mod dsp;
mod env;
mod error;
mod event;
mod flash_boot;
mod frames;
mod held;
mod idle;
mod idle_gate;
mod input;
mod install;
mod installed;
mod job;
mod jobs;
mod link_rows;
mod load;
mod load_options;
mod loaded;
mod memory;
mod midi_usb;
mod mode;
mod pacing;
mod pair_store;
mod patch_boot;
mod probes;
mod profile;
mod reload_state;
mod reset;
mod restore;
mod run_loop;
mod sampler;
pub use sampler::Sampler;
mod runtime_figures;
mod runtime_report;
mod scenario_run;
mod schedule;
mod status;
mod swap;
#[cfg(any(test, feature = "test-support"))]
mod testing;

pub use advance::{Chunk, Stepped, UiStep};
pub use arming::RuntimeArming;
pub use audio_inputs::{AudioResolver, AudioSources, first_coupled_stock_base};
pub use boot_cache::BootCache;
pub use card::CardMount;
pub use card_boot::boot_card_ready;
pub use card_build::{CardBuild, CardReady};
pub use card_overlay::{CardReadError, apply_overlay_sectors, saved_overlay_applied};
#[cfg(feature = "sharc")]
pub use checkpoint::{CheckpointState, DEFAULT_WITHIN_S, digests};
pub use checkpoint_job::CheckpointJob;
#[cfg(feature = "sharc")]
use checkpoint_job::Quiet;
pub use dev_reload::DevReload;
pub use env::EnvPaths;
pub use error::{EngineError, EngineResult, ErrorKind};
pub use event::{CpuReset, EngineEvent, EngineEvents, Stamp};
pub use flash_boot::FlashBoot;
pub use held::Held;
pub use idle::IdleStatus;
pub use idle_gate::{DEFAULT_HOLD_S, IdleGate};
pub use installed::{Installed, InstalledAs};
pub use job::{BOOT_LIMIT, Job, JobDone, JobKind, Ticket, Until};
pub use jobs::JobProgress;
pub use load::{
    ColdFireLoad, InitialButtons, LoadHost, LoadOutcome, LoadPlan, LoadRequest, MAX_SYX, Start,
    parse_initial_buttons, validate_initial_buttons,
};
pub use load_options::{AudioChoice, LaunchAudio, LoadOptions};
pub use loaded::{Loaded, PairInputs};
pub use mode::Mode;
pub use pacing::Pacing;
pub use pair_store::{BootClaim, BootHold, PairStore};
use patch_boot::PatchBoot;
#[cfg(feature = "sharc")]
pub use patch_boot::{CoupledBoot, dsp_boot_patch};
pub use patch_boot::{
    PHASE_COLDFIRE, PHASE_DSP, PHASE_WAITING, PatchBooted, PatchInstall, PatchNext, PatchPoll,
};
pub use reload_state::ReloadState;
pub use reset::{ResetStep, SoftResetOutcome};
pub use run_loop::{Advance, Wait};
pub use runtime_figures::{dsp_halted, frames, sink_underruns};
pub use runtime_report::load_runtime_report;
use runtime_report::{installed_runtime_info, patch_runtime_info};
pub use scenario_run::ScenarioRun;
pub use schedule::Scheduled;
pub use status::RuntimeStatus;

/// The guest: one runtime at a time, and what belongs to the session that installed it.
///
/// Its state is private: the plumbing reads and changes it through the methods in this module's files.
pub struct Engine {
    /// Where events go.
    sink: Arc<dyn EngineEvents>,
    paths: EnvPaths,
    /// The host's snapshot store of ready pairs.
    store: Arc<dyn PairStore>,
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
    /// The audio inputs the host launched with, and how a load picks among them.
    audio_sources: AudioSources,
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
    /// Guest coverage recording (`coverage.rs`), armed in every runtime installed from now on.
    coverage: coverage::Recording,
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
    /// Whether a free-running guest with nothing to do is left standing.
    idle: IdleGate,
    /// What the idle gate reads of the runtime of the epoch it last resolved for.
    idle_probe: idle::Probe,
    /// The guest woke from the idle gate since the plumbing last asked.
    woke: bool,
}

impl Engine {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        sink: Arc<dyn EngineEvents>,
        paths: EnvPaths,
        store: Arc<dyn PairStore>,
        arming: Arc<dyn RuntimeArming>,
        mode: Mode,
        dsp: bool,
        pace_free: bool,
        playback: bool,
        pcm_source: Option<Arc<PcmSource>>,
        audio: Option<AudioOptions>,
        audio_sources: AudioSources,
        scenario: Option<Scenario>,
    ) -> Self {
        Self {
            sink,
            paths,
            store,
            arming,
            runtime: None,
            read_error: None,
            overlay_set_aside: false,
            pcm_source,
            audio,
            audio_sources,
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
            coverage: coverage::Recording::default(),
            reset_ram: None,
            patch: None,
            reset_overlay: None,
            installed: None,
            chunk_tick: 0,
            idle: IdleGate::default(),
            idle_probe: idle::Probe::default(),
            woke: false,
        }
    }

    pub fn paths(&self) -> &EnvPaths {
        &self.paths
    }

    /// The host's snapshot store of ready pairs.
    pub fn store(&self) -> &Arc<dyn PairStore> {
        &self.store
    }

    /// The runtime, or the refusal when none is loaded.
    pub fn with_runtime<T>(
        &mut self,
        action: impl FnOnce(&mut Runtime) -> EngineResult<T>,
    ) -> EngineResult<T> {
        match self.runtime.as_mut() {
            Some(runtime) => action(runtime),
            None => Err(EngineError::no_firmware()),
        }
    }

    /// Change who advances the guest; the previous mode.
    pub fn set_mode(&mut self, mode: Mode) -> Mode {
        let previous = std::mem::replace(&mut self.mode, mode);
        self.emit(EngineEvent::Mode { mode: mode.name() });
        // A user pause or resume decides; the hold starts over.
        self.wake_idle();
        previous
    }

    /// The ColdFire state of the ready runtime (registers, RAM, peripherals, the card's write overlay) as snapshot bytes.
    pub fn save_state(&mut self) -> EngineResult<Vec<u8>> {
        let runtime = self.runtime.as_mut().ok_or_else(EngineError::no_firmware)?;
        runtime
            .save_state()
            .map_err(|e| EngineError::guest_fault(format!("snapshot: {e}")))
    }

    /// The write-watch sequence number of the running emulator: one per emulator object, so a snapshot restore into it keeps it.
    pub fn watch_seq(&self) -> Option<u32> {
        self.runtime.as_ref().and_then(|r| r.watch_seq())
    }

    /// Restart the scenario clock, as after a cold boot that reached ready.
    pub fn rebase_clock(&mut self) {
        if let Some(runtime) = self.runtime.as_mut() {
            runtime.rebase_clock();
        }
    }

    /// Where the guest is now, for the events and replies that carry it.
    pub fn stamp(&self) -> Stamp {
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
    pub fn emit(&self, event: EngineEvent) {
        self.sink.emit(self.stamp(), event);
    }
}
