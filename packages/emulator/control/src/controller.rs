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
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use digi_coupled::{
    AudioOptions, CoupledRuntime as Runtime, STEP_CHUNK,
    pcm_observer::PcmSource,
    scenario::{self, Action, Scenario},
};
use elektron_native_boot::Snapshot;
use emmc_card::{Card, CardIdentity, RandomAccessRead};
use serde_json::{Value, json};
use sharc_peer::dsp_patch::DspPatch;

use crate::{
    cardmirror::Mirror,
    cards::{self, CardPaths},
    devicefolders::{DeviceFolders, DeviceFoldersConfig, device_ok},
    events::Events,
    firmware::{self, Analysis},
    health::{self, Alert, Health},
    load,
    proto::{Params, RpcError, RpcResult, base64, code},
    runtime_patch,
    snapshot_store::{BootClaim, BootWait, SNAPSHOT_FORMAT, SnapshotStore, claim_boot_for},
};

//@mods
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
mod firmware_load;
mod firmware_patched;
mod firmware_stock;
mod flash_boot;
mod frames;
mod handle;
mod initial_buttons;
mod input;
mod job;
mod jobs;
mod load_offers;
mod loaded;
mod memory;
mod midi_usb;
mod mirror;
mod mode;
mod overlay;
mod pacing;
mod pair_dir;
mod pair_key;
mod patch_job;
mod patched_coupled;
mod probes;
mod profile;
mod run_loop;
mod runtime_access;
mod runtime_figures;
mod runtime_install;
mod runtime_report;
mod scenario_run;
mod schedule;
mod state;
mod status;
mod ui;

use audio_inputs::*;
use boot_reset::*;
use byte_params::*;
pub use card_identity::card_identity;
use card_identity::*;
use card_image::*;
use card_job::*;
pub use command::{Command, JsonReply, Reply, RpcReply};
pub use config::{AudioResolver, CardSource, Config};
use dev_reload::*;
use device_folders::*;
pub use firmware_load::MAX_SYX;
#[cfg_attr(not(feature = "sharc"), allow(unused_imports))]
use firmware_patched::*;
use flash_boot::*;
pub use handle::{Handle, spawn};
use initial_buttons::*;
use job::*;
use load_offers::*;
use loaded::*;
pub use mode::Mode;
pub use overlay::overlay_path;
use overlay::*;
use pair_dir::*;
#[cfg(feature = "sharc")]
use pair_key::*;
use patch_job::*;
use runtime_access::*;
use runtime_figures::*;
use runtime_report::*;
use scenario_run::*;
pub use scenario_run::{ScenarioSetup, load_scenario};
use schedule::*;
use status::*;
//@end

struct Controller {
    rx: mpsc::Receiver<Command>,
    /// The audio options in force: a loaded card's own ready state replaces the
    /// launch options' until a firmware is loaded without a card.
    audio: Option<AudioOptions>,
    audio_default: Option<AudioOptions>,
    /// The ready inputs of other devices (`Config::audio_alt`): a firmware of one of them boots coupled on its own DSP.
    audio_alt: Vec<AudioOptions>,
    /// Per-load audio inputs from the host (`Config::audio_resolver`); when set it replaces `audio_default`/`audio_alt`.
    audio_resolver: Option<AudioResolver>,
    run_dir: PathBuf,
    snapshot_dir: Option<PathBuf>,
    events: Events,
    on_quit: Option<Box<dyn Fn() + Send>>,
    runtime: Option<Runtime>,
    pcm_source: Option<Arc<PcmSource>>,
    /// DSP blocks, instructions and idle-skipped instructions the worker had counted when `sharc.profile` started counting.
    sharc_profile_base: (u64, u64, u64),
    /// `cf.profile` and `sharc.profile` were switched on and not off since: a new runtime (firmware load, restart) starts them again.
    #[cfg(feature = "cf-profile")]
    cf_profile_wanted: bool,
    #[cfg(feature = "cf-profile")]
    cf_profile_peer_wanted: bool,
    #[cfg(feature = "sharc-profile")]
    sharc_profile_wanted: bool,
    /// How many times a new runtime re-armed each profile since the last explicit `enable` of that profile: the counters of a
    /// read restarted that many times, and the reader can tell its recording has a gap.
    #[cfg(feature = "cf-profile")]
    cf_profile_restarts: u64,
    #[cfg(feature = "cf-profile")]
    cf_profile_peer_restarts: u64,
    #[cfg(feature = "sharc-profile")]
    sharc_profile_restarts: u64,
    /// The session id the webview protocol checks.
    session: u64,
    /// Raised whenever the runtime is replaced, whoever asked.
    epoch: u64,
    loaded: Option<Loaded>,
    read_error: Option<ReadError>,
    startup_snapshot: Option<Snapshot>,
    scenario_run: Option<ScenarioRun>,
    mode: Mode,
    job: Option<Job>,
    schedule: Vec<Scheduled>,
    /// A frame a control chunk produced that the webview has not seen yet.
    held_frame: Option<Vec<u8>>,
    /// Panel LED values (and RGB) a control chunk consumed that the webview has not seen yet.
    held_leds: Option<(String, Option<String>)>,
    /// A card being built and booted on a worker thread.
    card_job: Option<CardJob>,
    /// A patched MAIN being cold booted with DSP audio on a worker thread.
    patch_job: Option<PatchJob>,
    /// Shared with `Handle::working`.
    working: Arc<AtomicBool>,
    /// The last card job's outcome, for `card.status`.
    card_last: Value,
    /// The +Drive folder the loaded card was built from, with the card image it belongs to:
    /// `card.export` without a `dir` writes there, and a quit does so when `sync` was set.
    card_folder: Option<CardFolder>,
    /// The module store mirrored to the folder of the loaded device (`card.folder`, `card.sync`); `mirror_select` follows the device.
    mirror: Option<Mirror>,
    /// The mirror runs (`--mirror-dir` or the device folders with sync).
    mirror_on: bool,
    /// `--mirror-dir`: the folder of the first device that loads.
    mirror_first: Option<PathBuf>,
    /// The folder of each device (the user's choices and the defaults).
    folders: DeviceFolders,
    /// Build the card of a load from the device's folder (`device_folders` is set).
    device_cards: bool,
    /// Export the card's changes to the device's folder on quit (`device_folders.sync`).
    folder_sync: bool,
    /// The running card was built from this device folder: (image, folder). A card the user chose (samples) is not.
    auto_card: Option<(PathBuf, PathBuf)>,
    /// The card `default_card` just built from a device folder, taken by the load that mounts it.
    next_auto: Option<(PathBuf, PathBuf)>,
    /// Press NO once the runtime is ready (closes DT2's FILE SYSTEM OK modal).
    auto_no: bool,
    /// `firmware.load {auto_no}`: press NO once the runtime it installs is ready.
    want_auto_no: bool,
    /// `Config::playback`.
    host_playback: bool,
    /// `Config::pace_free`.
    pace_free: bool,
    /// The wall clock and the emulated instruction count at the start of the current paced stretch (see `must_wait_for_clock`).
    pace_anchor: Option<(Instant, u64)>,
    /// Taken by the first load that mounts a card image.
    startup_card_folder: Option<CardSource>,
    repo_root: Option<PathBuf>,
    /// `Config::runtime_cache_dir`.
    runtime_cache_dir: Option<PathBuf>,
    /// `Config::plusdrive_out_dir`.
    plusdrive_out_dir: Option<PathBuf>,
    /// The last guest flash that installed the current image. Explicit loads drop the receipt.
    flash_boot: Option<FlashBoot>,
    /// The ready state `dev.reload` restores before it writes module code (see `rpc_dev_reload`).
    reload: Option<ReloadState>,
    /// The `runtime.maps` answer for the image with this SHA-256 (the apply that makes it takes about a second).
    maps_cache: Option<(String, Value)>,
    quit: bool,
    /// Fault, DSP halt and main-loop stall detection (events `fault`, `halt`, `stall`).
    health: Health,
    /// Live CPU meters (`status.load`).
    load_meter: load::Meter,
    health_tick: u32,
    /// The guest wrote SOFTRST to RCM.RCR (`Status::soft_reset`): the boot is restarted when the running job has finished.
    reset_pending: bool,
    /// The card writes of the run that asked for the reset, for the cold boot that follows (the card keeps its contents).
    reset_overlay: Option<Vec<emmc_card::CardOverlaySector>>,
    /// `card.reset_overlay` set the saved overlay aside: this session's card writes are not saved or exported at quit. A new
    /// runtime (the reload that follows) clears it.
    overlay_set_aside: bool,
    /// The DSP choice in force (`Config::dsp`, then the last `firmware.load {dsp}`): false boots ColdFire only, with the responder for a peer CPU.
    dsp: bool,
    /// `Config::dsp`, kept for `status.dsp_flag`.
    dsp_flag: Option<bool>,
    /// Soft resets in a row before the boot got ready (a bound for boot loops).
    boot_resets: u32,
    /// CPU exceptions run the guest's handler (RPC `cpu.exceptions`), for every runtime installed from now on.
    deliver_exceptions: bool,
    /// The PC probe (RPC `pc.probe.set`), armed in every runtime installed from now on, so it is active from reset.
    pc_probe: Option<elektron_native_boot::PcProbeSpec>,
    /// The RAM range the model keeps across a soft reset (`keep_ram` of the device profile), as the guest left it, for the cold boot that follows.
    reset_ram: Option<Vec<u8>>,
}

/// `plus_drive/` for the device folders: `$DIGI_PLUS_DRIVE`, else the repository's (the app runs from a checkout). None outside one.
fn default_plus_drive_root(repo_root: Option<&Path>) -> Option<PathBuf> {
    std::env::var_os("DIGI_PLUS_DRIVE")
        .map(PathBuf::from)
        .or_else(|| {
            runtime_patch::find_root(repo_root)
                .ok()
                .map(|root| root.join("plus_drive"))
        })
}

impl Controller {
    fn new(rx: mpsc::Receiver<Command>, config: Config) -> Self {
        Self {
            rx,
            audio_default: config.audio.clone(),
            audio_alt: config.audio_alt,
            audio_resolver: config.audio_resolver,
            audio: config.audio.filter(|_| config.dsp != Some(false)),
            run_dir: config.run_dir,
            snapshot_dir: config.snapshot_dir,
            events: config.events,
            on_quit: config.on_quit,
            runtime: None,
            pcm_source: config.pcm_source,
            sharc_profile_base: (0, 0, 0),
            #[cfg(feature = "cf-profile")]
            cf_profile_wanted: false,
            #[cfg(feature = "cf-profile")]
            cf_profile_peer_wanted: false,
            #[cfg(feature = "sharc-profile")]
            sharc_profile_wanted: false,
            #[cfg(feature = "cf-profile")]
            cf_profile_restarts: 0,
            #[cfg(feature = "cf-profile")]
            cf_profile_peer_restarts: 0,
            #[cfg(feature = "sharc-profile")]
            sharc_profile_restarts: 0,
            session: 0,
            epoch: 0,
            loaded: None,
            read_error: None,
            startup_snapshot: None,
            scenario_run: config.scenario.map(|setup| ScenarioRun {
                scenario: setup.scenario,
                next: 0,
                started: None,
            }),
            mode: config.mode,
            job: None,
            schedule: Vec::new(),
            held_frame: None,
            held_leds: None,
            card_job: None,
            patch_job: None,
            working: Arc::new(AtomicBool::new(false)),
            card_last: json!({"state": "idle"}),
            card_folder: None,
            mirror: None,
            mirror_on: config.mirror_dir.is_some()
                || config.device_folders.as_ref().is_some_and(|f| f.sync),
            mirror_first: config.mirror_dir,
            device_cards: config.device_folders.is_some(),
            folder_sync: config.device_folders.as_ref().is_some_and(|f| f.sync),
            folders: match &config.device_folders {
                Some(f) => DeviceFolders::new(
                    f.root
                        .clone()
                        .or_else(|| default_plus_drive_root(config.repo_root.as_deref())),
                    f.choices.clone(),
                ),
                None => DeviceFolders::default(),
            },
            auto_card: None,
            next_auto: None,
            auto_no: false,
            want_auto_no: false,
            host_playback: config.playback,
            pace_free: config.pace_free,
            pace_anchor: None,
            startup_card_folder: config.card_folder,
            repo_root: config.repo_root,
            runtime_cache_dir: config.runtime_cache_dir,
            plusdrive_out_dir: config.plusdrive_out_dir,
            flash_boot: None,
            reload: None,
            maps_cache: None,
            quit: false,
            health: Health::new(
                std::env::var("DIGI_STALL_MS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(health::DEFAULT_STALL_MS),
            ),
            load_meter: load::Meter::default(),
            health_tick: 0,
            reset_pending: false,
            reset_overlay: None,
            overlay_set_aside: false,
            boot_resets: 0,
            deliver_exceptions: false,
            pc_probe: None,
            reset_ram: None,
            dsp: config.dsp.unwrap_or(true),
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
                token <= self.session
            } else {
                token != self.session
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
                "dsp_active": self.runtime.as_ref().is_some_and(|r| r.companion_kind().as_str() == "sharc"),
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
            "guard.report" => self
                .with_runtime(|r| Ok(serde_json::to_value(r.guard_report()).unwrap_or(Value::Null)))
                .map(Some),
            "pc.probe.set" => self.rpc_pc_probe_set(&p).map(Some),
            "pc.probe.report" => self.with_runtime(|r| Ok(r.pc_probe_report())).map(Some),
            "pc.probe.clear" => self
                .with_runtime(|r| {
                    r.clear_pc_probe();
                    Ok(json!({"cleared": true}))
                })
                .map(Some),
            "guard.clear" => self
                .with_runtime(|r| {
                    r.clear_guard_hits();
                    Ok(json!({"cleared": true}))
                })
                .map(Some),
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
            "diagnostics" => self.with_runtime(|r| Ok(r.diagnostics())).map(Some),
            "audio.report" => self
                .with_runtime(|r| Ok(r.audio_status().unwrap_or(Value::Null)))
                .map(|audio| Some(json!({ "audio": audio }))),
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
                self.runtime = None;
                Ok(Some(json!({"quitting": true})))
            }
            other => Err(RpcError::new(
                code::METHOD_NOT_FOUND,
                format!("unknown method {other}"),
            )),
        };
        if let (Some(token), true, true) = (token, starts_session, outcome.is_ok()) {
            self.session = token;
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

    // ----- the module store as a folder (cardmirror.rs, plusdrive mirror.rs) -------------------------------------------
}

// ----- patched MAIN with DSP audio: the coupled cold boot ---------------------

impl Controller {}

// ----- cards: a folder of WAV files to a running DT2 -------------------------

impl Controller {}

/// Save a ready runtime's ColdFire snapshot; the path on success.
fn save_cache(runtime: &mut Runtime, path: &Path) -> Result<Option<String>, RpcError> {
    let data = runtime
        .save_state()
        .map_err(|e| RpcError::new(code::GUEST_FAULT, format!("snapshot: {e}")))?;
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

#[cfg(test)]
mod tests;
