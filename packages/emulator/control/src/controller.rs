//! The emulator controller: one owner thread for the (`!Send`) coupled
//! runtime, driven by commands. The desktop app's webview commands and the
//! protocol's RPC requests are two front ends to the same loop; both are
//! plain messages on one channel, so any host (desktop, daemon, a browser
//! worker with its own dispatcher) uses the same controller.
//!
//! The loop serves a command whenever one is waiting and otherwise advances
//! the guest by one chunk when a job (`step`, `run_until`, a cold boot) or the
//! free-run mode asks for it, so the UI and status requests stay live while a
//! job runs. See `docs/design/emulator-control.md`.

use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use digi_coupled::{
    AudioOptions, CoupledRuntime as Runtime,
    pcm_observer::PcmSource,
    scenario::{self, Action, Scenario},
};
use elektron_native_boot::Snapshot;
use emmc_card::{Card, CardIdentity, RandomAccessRead};
use serde_json::{Value, json};
use sharc_peer::dsp_patch::DspPatch;

#[cfg(feature = "sharc")]
use crate::snapshot_store::{BootClaim, BootWait, claim_boot_for};
use crate::{
    cardmirror::Mirror,
    cards::{self, CardPaths},
    devicefolders::{DeviceFolders, DeviceFoldersConfig, device_ok},
    engine::{
        self, AudioChoice, Chunk, ColdFireLoad, Engine, EngineError, EngineEvent, EnvPaths,
        JobDone, JobKind, JobProgress, LoadOptions, LoadPlan, Loaded, PHASE_COLDFIRE, PHASE_DSP,
        PatchBooted, PatchInstall, PatchNext, ResetStep, RuntimeStatus, Start, Ticket, UiStep,
        Until, apply_overlay_sectors, load_runtime_report, patch_runtime_info,
        saved_overlay_applied,
    },
    events::Events,
    firmware::{self, Analysis},
    health::{self, Alert, Health},
    load,
    proto::{Params, RpcError, RpcResult, base64, code},
    runtime_patch,
    snapshot_store::{SNAPSHOT_FORMAT, SnapshotStore},
};

mod audio_inputs;
mod boot_reset;
mod busy;
mod byte_params;
mod card_export;
mod card_identity;
mod card_image;
mod card_job;
mod card_load;
mod card_overlay;
mod checkpoint;
mod command;
mod config;
mod dev_reload;
mod device_folders;
mod dsp;
mod engine_error;
mod event_out;
mod firmware_load;
mod firmware_patched;
mod firmware_stock;
mod folder_state;
mod frames;
mod handle;
mod initial_buttons;
mod input;
mod jobs;
mod load_offers;
mod memory;
mod midi_usb;
mod mirror;
mod overlay;
mod pair_dir;
mod pair_key;
mod patch_job;
mod patched_coupled;
mod probes;
mod profile;
mod profiling;
mod run_loop;
mod runtime_access;
mod runtime_install;
mod scenario_run;
mod schedule;
mod state;
mod status;
mod ui;

pub use crate::engine::Mode;
use audio_inputs::*;
use byte_params::*;
pub use card_identity::card_identity;
use card_identity::*;
use card_image::*;
use card_job::*;
pub use command::{Command, JsonReply, Reply, RpcReply};
pub use config::{AudioResolver, CardSource, Config};
use device_folders::*;
use event_out::EventOut;
pub use firmware_load::MAX_SYX;
use folder_state::*;
pub use handle::{Handle, spawn};
use initial_buttons::*;
use load_offers::*;
pub use overlay::overlay_path;
use overlay::*;
use pair_dir::*;
#[cfg(feature = "sharc")]
use pair_key::*;
use patch_job::*;
use profiling::*;
use runtime_access::*;
pub use scenario_run::{ScenarioSetup, load_scenario};
use status::*;

struct Controller {
    rx: mpsc::Receiver<Command>,
    /// The guest: the runtime, its firmware session, jobs and inputs.
    engine: Engine,
    /// Where the engine's events go, with the session id they carry.
    out: Arc<EventOut>,
    /// The requests waiting for their job: a job ticket matched to the reply it ends with.
    replies: HashMap<Ticket, RpcReply>,
    /// The launch audio options; the audio in force lives in the engine.
    audio_default: Option<AudioOptions>,
    /// The ready inputs of other devices (`Config::audio_alt`): a firmware of one of them boots coupled on its own DSP.
    audio_alt: Vec<AudioOptions>,
    /// Per-load audio inputs from the host (`Config::audio_resolver`); when set it replaces `audio_default`/`audio_alt`.
    audio_resolver: Option<AudioResolver>,
    run_dir: PathBuf,
    snapshot_dir: Option<PathBuf>,
    on_quit: Option<Box<dyn Fn() + Send>>,
    /// The profilers a client switched on, for the runtimes that follow (the engine arms each runtime it installs from it).
    #[cfg_attr(
        not(any(feature = "cf-profile", feature = "sharc-profile")),
        allow(dead_code)
    )]
    profiling: Arc<Mutex<Profiling>>,
    read_error: Option<ReadError>,
    /// A card being built and booted on a worker thread.
    card_job: Option<CardJob>,
    /// The worker thread's outcome of a patched MAIN being cold booted with DSP audio (the engine holds the boot).
    patch_done: Option<mpsc::Receiver<Result<PatchBooted, String>>>,
    /// Shared with `Handle::working`.
    working: Arc<AtomicBool>,
    /// The last card job's outcome, for `card.status`.
    card_last: Value,
    /// The +Drive folder the loaded card was built from, with the card image it belongs to:
    /// `card.export` without a `dir` writes there, and a quit does so when `sync` was set.
    card_folder: Option<CardFolder>,
    /// The device folders of the card, the mirror that follows them and the card built from one.
    folder_state: FolderState,
    /// Taken by the first load that mounts a card image.
    startup_card_folder: Option<CardSource>,
    /// `Config::plusdrive_out_dir`.
    plusdrive_out_dir: Option<PathBuf>,
    quit: bool,
    /// Fault, DSP halt and main-loop stall detection (events `fault`, `halt`, `stall`).
    health: Health,
    /// Live CPU meters (`status.load`).
    load_meter: load::Meter,
    /// `card.reset_overlay` set the saved overlay aside: this session's card writes are not saved or exported at quit. A new
    /// runtime (the reload that follows) clears it.
    overlay_set_aside: bool,
    /// `Config::dsp`, kept for `status.dsp_flag`.
    dsp_flag: Option<bool>,
}

impl Controller {
    fn new(rx: mpsc::Receiver<Command>, config: Config) -> Self {
        let out = Arc::new(EventOut::new(config.events));
        let profiling = Arc::new(Mutex::new(Profiling::new()));
        let engine = Engine::new(
            out.clone(),
            EnvPaths {
                repo_root: config.repo_root.clone(),
                runtime_cache_dir: config.runtime_cache_dir,
            },
            card_image::card_for,
            Arc::new(ProfileArming(profiling.clone())),
            config.mode,
            config.dsp.unwrap_or(true),
            config.pace_free,
            config.playback,
            config.pcm_source,
            config.audio.clone().filter(|_| config.dsp != Some(false)),
            config.scenario.map(|setup| setup.scenario),
        );
        Self {
            rx,
            engine,
            out,
            replies: HashMap::new(),
            audio_default: config.audio.clone(),
            audio_alt: config.audio_alt,
            audio_resolver: config.audio_resolver,
            run_dir: config.run_dir,
            snapshot_dir: config.snapshot_dir,
            on_quit: config.on_quit,
            profiling,
            read_error: None,
            card_job: None,
            patch_done: None,
            working: Arc::new(AtomicBool::new(false)),
            card_last: json!({"state": "idle"}),
            card_folder: None,
            folder_state: FolderState::new(
                config.device_folders.as_ref(),
                config.mirror_dir,
                config.repo_root.as_deref(),
            ),
            startup_card_folder: config.card_folder,
            plusdrive_out_dir: config.plusdrive_out_dir,
            quit: false,
            health: Health::new(
                std::env::var("DIGI_STALL_MS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(health::DEFAULT_STALL_MS),
            ),
            load_meter: load::Meter::default(),
            overlay_set_aside: false,
            dsp_flag: config.dsp,
        }
    }

    // ----- shared helpers -------------------------------------------------

    // ----- webview commands (the pre-existing protocol) --------------------

    // ----- jobs and free running ------------------------------------------

    // ----- the control protocol --------------------------------------------

    fn rpc(&mut self, method: &str, params: &Value, reply: RpcReply) {
        let p = Params(params);
        // `session`: the webview's session token (`emu_call`). `firmware.load` and `restart` start a new session with it (it must
        // be newer than the current one, and is taken when the call succeeds); every other method must carry the current one.
        let token = match p.opt_u64("session") {
            Ok(token) => token,
            Err(error) => {
                let _ = reply.send(Err(error));
                return;
            }
        };
        let starts_session = matches!(method, "firmware.load" | "restart");
        if let Some(token) = token
            && if starts_session {
                token <= self.out.session()
            } else {
                token != self.out.session()
            }
        {
            let _ = reply.send(Err(RpcError::new(
                code::STALE_SESSION,
                "stale emulator session",
            )));
            return;
        }
        let outcome: Result<Option<Value>, RpcError> = match method {
            "status" => self.rpc_status().map(Some),
            "profile.capabilities" => Ok(Some(json!({
                "main_pc": cfg!(feature = "cf-profile"),
                "dsp_pc": cfg!(feature = "sharc-profile"),
                "dsp_active": self.engine.dsp_active(),
            }))),
            "run.mode" => self.rpc_run_mode(&p).map(Some),
            "step" => self.rpc_step(&p, &reply),
            "run_until" => self.rpc_run_until(&p, &reply),
            "firmware.load" => self.rpc_firmware_load(&p, &reply),
            "restart" => self.rpc_restart(&p, &reply),
            "input.button" | "input.turn" => self.rpc_input(method, &p).map(Some),
            "input.tap" => self.rpc_tap(&p).map(Some),
            "input.schedule" => self.rpc_schedule(&p).map(Some),
            "inputs.recorded" => self.rpc_recorded().map(Some),
            "framebuffer.get" => self.rpc_framebuffer(&p).map(Some),
            "leds.get" => self.rpc_leds().map(Some),
            "mem.cf.peek" => self.rpc_mem_peek(&p).map(Some),
            "mem.cf.poke" => self.rpc_mem_poke(&p).map(Some),
            "mem.peer.peek" => self.rpc_mem_peer_peek(&p).map(Some),
            "flash.status" => self.rpc_flash_status().map(Some),
            "flash.read" => self.rpc_flash_read(&p).map(Some),
            "mem.cf.write" => self.rpc_mem_write(&p).map(Some),
            "dev.reload" => self.rpc_dev_reload(&p, &reply),
            "runtime.maps" => self.rpc_runtime_maps(&p).map(Some),
            "guard.set" => self.rpc_guard_set(&p).map(Some),
            "guard.report" => self.engine.guard_report().map(Some).map_err(Into::into),
            "pc.probe.set" => self.rpc_pc_probe_set(&p).map(Some),
            "pc.probe.report" => self.engine.pc_probe_report().map(Some).map_err(Into::into),
            "pc.probe.clear" => self
                .engine
                .clear_pc_probe()
                .map(|()| Some(json!({"cleared": true})))
                .map_err(Into::into),
            "guard.clear" => self
                .engine
                .clear_guards()
                .map(|()| Some(json!({"cleared": true})))
                .map_err(Into::into),
            "card.overlay" => self.rpc_card_overlay(&p).map(Some),
            "midi.in" | "midi.usb.in" => self.rpc_midi_in(method, &p).map(Some),
            "midi.out" | "midi.usb.out" => self.rpc_midi_out(method, &p).map(Some),
            "usb.bulk.in" => self.rpc_bulk_in(&p).map(Some),
            "usb.bulk.out" => self.rpc_bulk_out(&p).map(Some),
            "usb.ctrl" => self.rpc_usb_ctrl(&p).map(Some),
            "usb.phy" => self.rpc_usb_phy(&p).map(Some),
            "card.export" => self.rpc_card_export(&p).map(Some),
            "watchdog.config" => self.rpc_watchdog(&p).map(Some),
            "cpu.exceptions" => self.rpc_cpu_exceptions(&p).map(Some),
            "diagnostics" => self.engine.diagnostics().map(Some).map_err(Into::into),
            "audio.report" => self
                .engine
                .audio_report()
                .map(|audio| Some(json!({ "audio": audio })))
                .map_err(Into::into),
            "state.digest" => self.rpc_state_digest(&p).map(Some),
            "state.save" => self.rpc_state_save(&p).map(Some),
            "checkpoint" => self.rpc_checkpoint(&p, &reply),
            "state.load" => self.rpc_state_load(&p).map(Some),
            "pcm.tap" => self.rpc_pcm_tap(&p).map(Some),
            "cf.profile" => self.rpc_cf_profile(&p).map(Some),
            "sharc.profile" => self.rpc_sharc_profile(&p).map(Some),
            "dsp.peek" => self.rpc_dsp_peek(&p).map(Some),
            "dsp.peek_word" => self.rpc_dsp_peek_word(&p).map(Some),
            "dsp.patch" => self.rpc_dsp_patch(&p).map(Some),
            "dsp.ddr_monitor" => self.rpc_dsp_ddr_monitor(&p).map(Some),
            "card.load" => self.rpc_card_load(&p, &reply),
            "card.status" => Ok(Some(self.card_status())),
            "card.folder" => self.rpc_card_folder().map(Some),
            "card.device_folder" => self.rpc_card_device_folder(&p).map(Some),
            "card.folder_set" => self.rpc_card_folder_set(&p).map(Some),
            "card.sync" => self.rpc_card_sync().map(Some),
            "card.reset_overlay" => self.rpc_card_reset_overlay().map(Some),
            "job.cancel" => Ok(Some(json!({"cancelled": self.cancel_job()}))),
            "quit" => {
                self.quit = true;
                self.finish_card();
                self.engine.runtime = None;
                Ok(Some(json!({"quitting": true})))
            }
            other => Err(RpcError::new(
                code::METHOD_NOT_FOUND,
                format!("unknown method {other}"),
            )),
        };
        if let (Some(token), true, true) = (token, starts_session, outcome.is_ok()) {
            self.out.set_session(token);
        }
        match outcome {
            Ok(Some(value)) => {
                let _ = reply.send(Ok(self.envelope(value)));
            }
            Ok(None) => {} // a job now holds the reply
            Err(error) => {
                let _ = reply.send(Err(error));
            }
        }
        if self.quit
            && let Some(hook) = self.on_quit.take()
        {
            hook();
        }
    }
}

/// Write a ColdFire snapshot whole (`.part`, then renamed); the path on success.
fn write_snapshot(path: &Path, data: &[u8]) -> Result<Option<String>, RpcError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| RpcError::io(format!("{parent:?}: {e}")))?;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let partial = path.with_extension(format!("snap.{}.{nanos}.part", std::process::id()));
    std::fs::write(&partial, data).map_err(|e| RpcError::io(format!("{partial:?}: {e}")))?;
    std::fs::rename(&partial, path).map_err(|e| RpcError::io(format!("{path:?}: {e}")))?;
    Ok(Some(path.display().to_string()))
}
