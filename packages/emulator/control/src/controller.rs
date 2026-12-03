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

    fn rpc_restart(&mut self, p: &Params, reply: &RpcReply) -> Result<Option<Value>, RpcError> {
        let Some(loaded) = self.loaded.as_ref() else {
            return no_firmware();
        };
        // The card stays when the user chose it; a card built from the device's folder is built again from the folder as it is now
        // (a folder chosen in the Card panel applies here).
        let own = self.auto_card.as_ref().map(|(image, _)| image);
        let params = json!({
            "bytes": true, "force": true, "start": "auto", "restart": true,
            "auto_no": p.opt_bool("auto_no")?.unwrap_or(false),
            "card": loaded.card.as_ref().filter(|c| Some(*c) != own).map(|c| c.display().to_string()),
        });
        let current = loaded.current.clone();
        self.firmware_load(&Params(&params), current, reply)
    }

    fn rpc_firmware_load(
        &mut self,
        p: &Params,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let path = p.str("syx")?;
        let bytes = std::fs::read(path).map_err(|e| RpcError::io(format!("{path}: {e}")))?;
        if let Some(expected) = p.opt_str("source_sha256")?
            && firmware::sha256_hex(&bytes) != expected
        {
            return Err(RpcError::new(
                code::FIRMWARE_REJECTED,
                "the selected firmware differs from the saved session",
            ));
        }
        self.firmware_load(p, bytes, reply)
    }

    /// `firmware.load`: decide how to get from the running firmware to `bytes`
    /// (see the design's "Firmware injection"), do it, and report.
    /// Loads firmware. The load reads the DSP choice from `self.dsp`, so a `dsp` parameter is applied first and put back when the
    /// load fails: a rejected image must not change the choice of the running firmware.
    fn firmware_load(
        &mut self,
        p: &Params,
        bytes: Vec<u8>,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let before = self.dsp;
        let result = self.firmware_load_inner(p, bytes, reply);
        if result.is_err() {
            self.dsp = before;
        } else {
            self.flash_boot = None;
        }
        result
    }

    fn firmware_load_inner(
        &mut self,
        p: &Params,
        mut bytes: Vec<u8>,
        reply: &RpcReply,
    ) -> Result<Option<Value>, RpcError> {
        let rejected = |m: String| RpcError::new(code::FIRMWARE_REJECTED, m);
        if self.job.is_some() || self.patch_job.is_some() {
            return Err(self.busy("loading firmware"));
        }
        if bytes.len() > MAX_SYX {
            return Err(rejected("firmware image exceeds 32 MiB".into()));
        }
        // What the running firmware wrote (a pending debounce) goes to its own device's folder before the next load switches the
        // mirror to the folder of the device it loads.
        self.mirror_flush();
        self.next_auto = None;
        let started = Instant::now();
        let start = p.opt_str("start")?.unwrap_or("auto");
        if !matches!(start, "auto" | "snapshot" | "cold") {
            return Err(RpcError::bad_params("start is auto, snapshot or cold"));
        }
        let initial_buttons = parse_initial_buttons(p.get("initial_buttons"))?;
        let force = p.opt_bool("force")?.unwrap_or(false);
        self.want_auto_no = p.opt_bool("auto_no")?.unwrap_or(false);
        let mut base_param = p.opt_str("base_sha256")?.map(str::to_ascii_lowercase);
        // `runtime`: patch the stock image with the device's patch set here (cached); a patched input is left as it is.
        let runtime_requested = p.opt_bool("runtime")?.unwrap_or(false);
        let patch_set = p.opt_str("patch_set")?;
        if patch_set.is_some() && !runtime_requested {
            return Err(RpcError::bad_params("patch_set needs runtime: true"));
        }
        // `replace`: load as the first firmware (nothing of the running one is reused, and a different device is fine): the webview's
        // Open and Reload. Without it the image is a variant of the running one (injection).
        let replace = p.opt_bool("replace")?.unwrap_or(false);
        let restart = p.opt_bool("restart")?.unwrap_or(false);
        // The image's device decides which of the caller's preferences apply (the UI sends its own unconditionally).
        let offers = LoadOffers::of(&bytes);
        let mut dsp_note = None;
        // `dsp`: the DSP choice of this load and the loads after it (true when the controller started without `--no-dsp`).
        if let Some(dsp) = p.opt_bool("dsp")? {
            if !offers.dsp_choice {
                dsp_note = Some(json!({
                    "requested": dsp, "in_force": self.dsp, "applied": false,
                    "reason": "device has no DSP choice",
                }));
            } else if dsp != self.dsp && !replace {
                return Err(RpcError::bad_params(
                    "dsp changes with replace: true (a load that starts the firmware over)",
                ));
            } else {
                self.dsp = dsp;
            }
        }
        let mut stock_base: Option<Vec<u8>> = None;
        let mut runtime_report = None;
        let runtime_requested = if runtime_requested && !offers.runtime {
            runtime_report = Some(json!({
                "patched": false,
                "skipped": "device has no digikit runtime",
                "reason": "runtime: skipped (device has no digikit runtime)",
            }));
            false
        } else {
            runtime_requested
        };
        if runtime_requested {
            let set = patch_set.unwrap_or("emulator");
            let started = Instant::now();
            let patch_error = |m: String| rejected(format!("runtime patch: {m}"));
            let root = runtime_patch::find_root(self.repo_root.as_deref()).map_err(&patch_error)?;
            match runtime_patch::prepare(&root, self.runtime_cache_dir.as_deref(), &bytes, set)
                .map_err(&patch_error)?
            {
                runtime_patch::Outcome::AlreadyPatched => {
                    runtime_report =
                        Some(json!({"patched": false, "reason": "the input has a patch record"}));
                }
                runtime_patch::Outcome::Patched(patched) => {
                    runtime_report = Some(json!({
                        "patched": true, "set": patched.set, "cache_hit": patched.cache_hit,
                        "has_runtime": patched.image_id.is_some(),
                        "image_id": patched.image_id.map(|id| patchkit::error::hex(&id)),
                        "modules": patched.modules, "base_sha256": patched.base_sha256,
                        "cache_file": patched.cache_file.display().to_string(),
                        "seconds": started.elapsed().as_secs_f64(),
                    }));
                    base_param.get_or_insert_with(|| patched.base_sha256.clone());
                    stock_base = Some(std::mem::replace(&mut bytes, patched.syx));
                }
            }
        }
        let card_param = p.opt_str("card")?.map(PathBuf::from);
        let patch = match p.opt_str("dsp_patch")? {
            Some(file) => {
                let text = std::fs::read_to_string(file)
                    .map_err(|e| RpcError::io(format!("{file}: {e}")))?;
                Some(DspPatch::parse(&text).map_err(RpcError::bad_params)?)
            }
            None => None,
        };
        let new = Analysis::of(&bytes).map_err(&rejected)?;
        if let Some(expected) = p.opt_str("image_sha256")?
            && new.sha256 != expected
        {
            return Err(rejected(
                "the patched image differs from the saved session".into(),
            ));
        }
        if let Some(patch) = &patch
            && let Some(base) = &patch.base_sha256
            && *base != new.sha256
            && !base.bytes().all(|b| b == b'0')
        {
            return Err(rejected(format!(
                "dsp_patch BASE {base} is not this .syx ({})",
                new.sha256
            )));
        }
        let mut report = json!({
            "syx_sha256": new.sha256, "start_requested": start,
            "main_changed": false, "sections_changed": [],
            "dsp": null, "audio": false, "cache_hit": false, "snapshot_ok": false,
        });
        if let Some(note) = dsp_note {
            report["dsp_choice"] = note;
        }
        if let Some(error) = offers.registry_error {
            report["offers_error"] = json!(error);
        }
        // Fields a caller that loads on behalf of another method (`dev.reload`) adds to the report, the cold boot's included.
        if let Some(extra) = p.get("report_extra").and_then(Value::as_object) {
            for (key, value) in extra {
                if key != "runtime" {
                    report[key.as_str()] = value.clone();
                }
            }
        }
        let kept = if restart {
            self.loaded
                .as_ref()
                .filter(|l| l.current == bytes)
                .and_then(|l| l.runtime_info.clone())
        } else {
            None
        };
        if let Some(r) = load_runtime_report(runtime_report, kept) {
            report["runtime"] = r;
        }

        // Running firmware to compare with.
        if self.loaded.is_some() {
            let loaded = self.loaded.as_mut().expect("loaded");
            loaded.ensure_analysis().map_err(&rejected)?;
        }
        if let Some(buttons) = &initial_buttons {
            let base = base_param
                .as_deref()
                .or_else(|| {
                    (!replace)
                        .then(|| self.loaded.as_ref().map(|l| l.base_sha.as_str()))
                        .flatten()
                })
                .unwrap_or(&new.sha256);
            let stock_main = !replace
                && self
                    .loaded
                    .as_ref()
                    .and_then(|l| l.base_analysis.as_ref())
                    .is_some_and(|a| a.main_sha256() == new.main_sha256());
            if base == new.sha256 || stock_main || !cfg!(feature = "sharc") {
                return Err(RpcError::bad_params(
                    "initial_buttons requires a patched coupled cold boot",
                ));
            }
            if !self
                .audio_for_base(base)
                .or_else(|| self.audio.clone())
                .is_some_and(|a| !a.zero)
            {
                return Err(RpcError::bad_params(
                    "initial_buttons requires configured coupled audio",
                ));
            }
            let registry = plusdrive_format::device_profile::Registry::load()
                .map_err(|e| rejected(e.to_string()))?;
            let (device, _) = registry
                .identify(base)
                .map_err(|e| rejected(e.to_string()))?;
            let panel = device
                .panel
                .as_ref()
                .ok_or_else(|| RpcError::bad_params("initial_buttons requires a panel profile"))?;
            validate_initial_buttons(panel, buttons)?;
        }
        if replace {
            // As `ui_load` always did: forget the running firmware, its card job and its audio setup.
            self.cancel_card();
            self.audio = if self.dsp {
                self.audio_for_base(base_param.as_deref().unwrap_or(&new.sha256))
            } else {
                None
            };
            self.card_last = json!({"state": "idle"});
            self.read_error = None;
            self.runtime = None;
            self.loaded = None;
        }
        let have_runtime = self.runtime.is_some() && self.loaded.is_some();
        if let (Some(base), Some(loaded)) = (&base_param, &self.loaded)
            && have_runtime
            && *base != loaded.base_sha
        {
            return Err(rejected(format!(
                "base_sha256 {base} is not the running firmware's base {}",
                loaded.base_sha
            )));
        }

        let job_started = if !have_runtime {
            // First load: stock when the file is a known one (or base_sha256
            // names itself), otherwise a patched build of `base_sha256`.
            let base_sha = base_param.clone().unwrap_or_else(|| new.sha256.clone());
            if base_sha != new.sha256 && stock_base.is_none() {
                let audio = self
                    .audio_for_base(&base_sha)
                    .or_else(|| self.audio.clone());
                stock_base =
                    first_coupled_stock_base(audio.as_ref(), &base_sha).map_err(&rejected)?;
            }
            let card = card_param
                .clone()
                .or_else(|| self.default_card(&bytes, stock_base.as_deref()));
            // A generic stock ready snapshot contains its own card overlay
            // and card-dependent RAM. A private card needs a ready state
            // built for its own image and checkpoint, even on stock MAIN.
            let private = card
                .as_deref()
                .is_some_and(|image| cards::private_card(image).is_some());
            if base_sha == new.sha256 && !private {
                self.load_stock(bytes, card, new, &mut report, start)?
            } else {
                self.load_patched(
                    bytes,
                    card,
                    new,
                    base_sha,
                    stock_base,
                    &mut report,
                    start,
                    initial_buttons.as_deref(),
                    reply,
                )?
            }
        } else {
            let loaded = self.loaded.as_ref().expect("loaded");
            let running = loaded.current_analysis.clone().expect("analysis");
            let base_analysis = loaded.base_analysis.clone();
            let base_bytes = loaded.base.clone();
            let base_sha = loaded.base_sha.clone();
            let changed = running.changed_sections(&new);
            report["sections_changed"] = json!(changed);
            let main_changed = changed.contains(&new.roles.main);
            report["main_changed"] = main_changed.into();
            if !main_changed && !force {
                if initial_buttons.is_some() {
                    return Err(RpcError::bad_params(
                        "initial_buttons cannot be applied to a hot load",
                    ));
                }
                self.load_hot(bytes, new, running, &mut report)?
            } else {
                // not for a hot load: it keeps the running card
                let card = card_param.or_else(|| self.default_card(&bytes, base_bytes.as_deref()));
                let stock_main = base_analysis
                    .as_ref()
                    .is_some_and(|b| b.main_sha256() == new.main_sha256());
                match base_bytes {
                    Some(base_bytes) if stock_main => self.load_stock_over(
                        base_bytes,
                        bytes,
                        card,
                        new,
                        base_analysis,
                        &mut report,
                        start,
                    )?,
                    base_bytes => self.load_patched(
                        bytes,
                        card,
                        new,
                        base_sha,
                        base_bytes,
                        &mut report,
                        start,
                        initial_buttons.as_deref(),
                        reply,
                    )?,
                }
            }
        };
        // A patch file on top of the .syx.
        if let Some(patch) = patch
            && !job_started
        {
            let ops = patch.ops.len();
            let injected = self
                .runtime
                .as_mut()
                .ok_or_else(RpcError::no_firmware)?
                .inject_dsp_patch(patch)
                .map_err(|e| RpcError::new(code::AUDIO_UNAVAILABLE, e))?;
            report["dsp_patch_file"] = json!({"ops": ops, "injected": injected});
            if report["start_used"] == "none" {
                report["start_used"] = "hot-dsp".into();
            }
        }
        if job_started {
            // The cold boot answers when it is ready.
            return Ok(None);
        }
        self.want_auto_no = false;
        report["seconds"] = started.elapsed().as_secs_f64().into();
        self.emit(
            "firmware.loaded",
            json!({"ok": true, "start_used": report["start_used"]}),
        );
        Ok(Some(report))
    }

    /// A MAIN the profile does not know: boot the patched build of
    /// `base_sha` (ColdFire only), from the snapshot cache when there is one
    /// and otherwise cold, saving the cache once it is ready.
    #[allow(clippy::too_many_arguments)]
    fn load_patched(
        &mut self,
        bytes: Vec<u8>,
        card: Option<PathBuf>,
        new: Analysis,
        base_sha: String,
        base_bytes: Option<Vec<u8>>,
        report: &mut Value,
        start: &str,
        initial_buttons: Option<&[(u8, bool)]>,
        reply: &RpcReply,
    ) -> Result<bool, RpcError> {
        if self.reset_overlay.is_none() && self.reset_ram.is_none() {
            self.boot_resets = 0;
        }
        let rejected = |m: String| RpcError::new(code::FIRMWARE_REJECTED, m);
        let main_sha = new
            .main_sha256()
            .ok_or_else(|| rejected("the firmware has no MAIN section".into()))?
            .to_string();
        // The ColdFire-only ready state holds the runtime's picture of the card (its store header and table), so it belongs to
        // the card it booted on: a state restored onto another card would write that picture back.
        let card_key = card_snapshot_key(
            card.as_deref(),
            std::env::var_os("DIGI_COLD_RELAX_FS").is_some(),
        );
        let zero = self.audio.as_ref().is_some_and(|audio| audio.zero);
        let mode = if zero { "-zero" } else { "" };
        let cache = self.snapshot_root().join(format!(
            "{main_sha}{card_key}-f{SNAPSHOT_FORMAT}{mode}.snap"
        ));
        // With coupled audio inputs for the base: boot the ColdFire and the
        // DSP together (or restore the cached pair).
        match self.load_patched_coupled(
            &bytes,
            &card,
            &new,
            &base_sha,
            &base_bytes,
            report,
            start,
            initial_buttons,
            reply,
        )? {
            #[cfg(feature = "sharc")]
            CoupledLoad::Done => return Ok(false),
            #[cfg(feature = "sharc")]
            CoupledLoad::Started => return Ok(true),
            CoupledLoad::Unavailable(why) => {
                if initial_buttons.is_some() {
                    return Err(rejected(format!(
                        "initial_buttons needs coupled cold boot: {why}"
                    )));
                }
                report["coupled_note"] = why.into();
            }
        }
        // A soft reset's private card/RAM state must neither restore nor replace the
        // initial-load cache for this MAIN. Keep it until installation succeeds.
        let resetting = self.reset_overlay.is_some() || self.reset_ram.is_some();
        let cache = (!resetting).then_some(cache);
        let (mut card_obj, error) = card_for(card.clone()).map_err(&rejected)?;
        if let Some(sectors) = &self.reset_overlay {
            apply_overlay_sectors(card_obj.get_or_insert_with(Card::default), sectors)
                .map_err(&rejected)?;
        }
        let used_card = saved_overlay_applied(card_obj.as_ref(), self.card_synced(card.as_deref()));
        let playback = self
            .audio
            .as_ref()
            .map_or(self.host_playback, |audio| audio.playback);
        let mut runtime =
            Runtime::new_patched(&bytes, card_obj, &base_sha, playback).map_err(&rejected)?;
        if zero {
            runtime.enable_zero_dsp_timing().map_err(&rejected)?;
        }
        if resetting || used_card || std::env::var_os("DIGI_COLD_RELAX_FS").is_some() {
            // A used card may skip the boot-time filesystem check, as on the coupled reset path.
            runtime.relax_fs_check();
        }
        if let Some(ram) = &self.reset_ram {
            let registry = plusdrive_format::device_profile::Registry::load()
                .map_err(|e| rejected(e.to_string()))?;
            let (device, _) = registry
                .identify(&base_sha)
                .map_err(|e| rejected(e.to_string()))?;
            let (base, size) = device
                .keep_ram
                .ok_or_else(|| rejected("soft reset RAM has no device keep range".into()))?;
            if ram.len() != size as usize || ram.len() % 4 != 0 {
                return Err(rejected(
                    "soft reset RAM does not match the device keep range".into(),
                ));
            }
            runtime.poke_ram(base, ram).map_err(&rejected)?;
        }
        // A ready snapshot holds no running peer CPU, and its key (MAIN, card) does not name the peer mode: one saved in
        // the responder mode, or by an earlier build, would restore a MAIN that already handed its peer program over, and the
        // peer would never start (0.00x for ever). A running peer boots cold; the responder (DSP off) keeps the cache.
        let cache = cache.filter(|_| boot_cache_applies(self.dsp, runtime.has_peer_cpu()));
        let cache_hit = start != "cold" && cache.as_ref().is_some_and(|p| p.is_file());
        if cache_hit && let Some(path) = &cache {
            SnapshotStore::used(path);
        }
        if let Some(path) = &cache {
            report["cache_dir"] = path.display().to_string().into();
        }
        report["audio"] = false.into();
        report["dsp"] = json!({
            "applied": false,
            "reason": "a patched MAIN boots the ColdFire side only; DSP state cannot be rebuilt",
        });
        let mut boot_job = false;
        if cache_hit {
            match std::fs::read(cache.as_ref().expect("cache hit"))
                .map_err(|e| e.to_string())
                .and_then(|data| runtime.restore_state(&data))
            {
                Ok(()) => {
                    report["start_used"] = "snapshot-cache".into();
                    report["cache_hit"] = true.into();
                    report["snapshot_ok"] = true.into();
                }
                Err(e) => {
                    if start == "snapshot" {
                        return Err(rejected(format!("cached snapshot unusable: {e}")));
                    }
                    // A fresh emulator for the cold start: a failed restore
                    // may have changed the state.
                    let (card_obj, new_error) = card_for(card.clone()).map_err(&rejected)?;
                    runtime = Runtime::new_patched(&bytes, card_obj, &base_sha, playback)
                        .map_err(&rejected)?;
                    if zero {
                        runtime.enable_zero_dsp_timing().map_err(&rejected)?;
                    }
                    report["cache_note"] = format!("cached snapshot unusable: {e}").into();
                    boot_job = true;
                    let _ = new_error;
                }
            }
        } else if start == "snapshot" {
            return Err(rejected(format!(
                "no cached snapshot for this MAIN ({}); start snapshot never boots cold",
                cache
                    .as_ref()
                    .map_or_else(|| "soft reset".into(), |p| p.display().to_string())
            )));
        } else {
            boot_job = true;
        }
        if boot_job {
            report["start_used"] = "cold".into();
        }
        self.loaded = Some(Loaded {
            base: base_bytes,
            base_sha,
            runtime_info: installed_runtime_info(&bytes, report),
            current: bytes,
            card,
            base_analysis: None,
            current_analysis: Some(new),
            pair: None,
        });
        self.install(runtime, error);
        self.reset_overlay = None;
        self.reset_ram = None;
        self.session = self.session.max(1);
        self.emit("session.changed", json!({"reason": "firmware.load"}));
        if boot_job {
            let partial = report.clone();
            self.start_job(
                JobKind::Boot {
                    cache,
                    limit: BOOT_LIMIT,
                },
                reply,
                None,
                partial,
                "firmware.load",
            )?;
            return Ok(true);
        }
        Ok(false)
    }
}

// ----- patched MAIN with DSP audio: the coupled cold boot ---------------------

impl Controller {}

// ----- cards: a folder of WAV files to a running DT2 -------------------------

impl Controller {}

/// Whether the ready-state snapshot cache of a patched MAIN applies: not to a device whose second CPU will run (the DSP choice
/// is on and the runtime has a peer CPU), because a snapshot does not carry that CPU.
fn boot_cache_applies(dsp: bool, has_peer_cpu: bool) -> bool {
    !(dsp && has_peer_cpu)
}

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
