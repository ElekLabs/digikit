//! What a host gives the controller at launch.

use super::*;

pub use crate::engine::AudioResolver;

pub struct Config {
    pub audio: Option<AudioOptions>,
    /// The desktop analyzer source, when the host supplies one.
    pub pcm_source: Option<Arc<PcmSource>>,
    /// The ready inputs (DSP image, DSP state, ColdFire snapshot) of other devices than `audio`'s, for a build with
    /// the second generated core: a firmware loaded for one of them boots coupled (audio, DSP, restart) instead of
    /// ColdFire only. Matched by the firmware the inputs were made for (`SOURCE.json`, else `expected_syx`).
    pub audio_alt: Vec<AudioOptions>,
    /// Resolves the audio inputs per firmware load from the base firmware's SHA-256 (the desktop app, from the device profile).
    /// An `Err` is reported as an `audio.unavailable` event and the load runs ColdFire only. None: `audio` and `audio_alt` apply.
    pub audio_resolver: Option<AudioResolver>,
    pub scenario: Option<ScenarioSetup>,
    pub mode: Mode,
    /// The run directory. Patched-firmware snapshots are cached in `Config::snapshot_dir`, else `<run_dir>/patched`, or in `DIGI_SNAPSHOT_DIR` when it is set
    /// (a store that many run dirs share: its entries are named by their content key).
    pub run_dir: PathBuf,
    /// An explicit snapshot store; it takes precedence over `DIGI_SNAPSHOT_DIR` and `<run_dir>/patched`. A host that gives
    /// identical cards a shared boot cache sets it, instead of the process environment.
    pub snapshot_dir: Option<PathBuf>,
    pub events: Events,
    /// Called on the controller thread when `quit` arrives, after the reply.
    pub on_quit: Option<Box<dyn Fn() + Send>>,
    /// Free running without a DSP audio session (a ColdFire-only runtime, as a DT2 opened in a session that has the DN2's audio inputs)
    /// waits for the wall clock: one emulated second per second. Without it such a runtime runs as fast as the CPU allows (about 20 times
    /// real time), and a mouse click on the faceplate lasts seconds of emulated time: the firmware sees a long press, so SETTINGS opens
    /// nothing. The desktop app sets it; the daemon and the tests keep the full speed.
    pub pace_free: bool,
    /// The host plays live audio (the desktop app; the daemon and the tests do not). A runtime built from `AudioOptions` follows
    /// `AudioOptions::playback` (the desktop sets both from `--no-audio`); a runtime built without options, a device with no
    /// SHARC+ profile, follows this, so every device's player (SHARC or peer CPU) has the one setting.
    pub playback: bool,
    /// The +Drive folder the startup card (`firmware.load`'s `card`) was built from: `card.export` writes
    /// there, and with `sync` a quit does so too.
    pub card_folder: Option<CardSource>,
    /// The folder the module store is mirrored to for the first load of the session (`--mirror-dir`); with `device_folders` it is only
    /// the default for the first device: a load of another device uses that device's folder. None: the device's own folder.
    pub mirror_dir: Option<PathBuf>,
    /// One folder per device (`plus_drive/<device>/` or the user's choice): the module store is mirrored to it, and the card of a load
    /// without a `card` is built from it (`devicefolders.rs`). None: only `mirror_dir`, if given.
    pub device_folders: Option<DeviceFoldersConfig>,
    /// The repository root that `firmware.load {runtime: true}` reads the module library and device files from
    /// (default: `$DIGI_REPO_ROOT`, else the working directory's repository; see `runtime_patch::find_root`).
    pub repo_root: Option<PathBuf>,
    /// The DSP choice the launcher asked for (`--no-dsp`, `--dsp-on`); the loads that do not name one use it (`firmware.load {dsp}`),
    /// None meaning on. On: coupled DSP audio when its inputs are set, a peer CPU that runs its program. Off: no DSP session, and the
    /// mailbox responder for a peer CPU. A webview reads it as `status.dsp_flag` and adopts it instead of its own saved choice.
    pub dsp: Option<bool>,
    /// Where runtime patching caches patched images (default `<repo root>/out/runtime-cache`); the desktop app uses its state directory.
    pub runtime_cache_dir: Option<PathBuf>,
    /// Where +Drive exports and mirror backups go when the request names none. `$DIGI_PLUSDRIVE_OUT` still wins;
    /// None: `out/plusdrive`.
    pub plusdrive_out_dir: Option<PathBuf>,
    /// Switch the idle gate on with this hold, in emulated seconds: a free-running guest with the transport stopped, silent output and
    /// no input then stands still until a request, an input or the end of a pause wakes it. None keeps the gate off, as the daemon, the
    /// harness and the tests need (they wait on emulated time); the desktop app sets it. `run.idle` changes it at run time.
    pub idle_hold_s: Option<f64>,
}

/// A +Drive folder and what to do with the firmware's changes to its card.
#[derive(Clone, Debug)]
pub struct CardSource {
    pub dir: PathBuf,
    /// Export the changes to `dir` when the session ends.
    pub sync: bool,
    /// Where exports and backups go (default `$DIGI_PLUSDRIVE_OUT` or `out/plusdrive`).
    pub out: Option<PathBuf>,
}

impl Config {
    pub fn new(audio: Option<AudioOptions>) -> Self {
        Self {
            audio,
            pcm_source: None,
            audio_alt: Vec::new(),
            audio_resolver: None,
            scenario: None,
            mode: Mode::Ui,
            run_dir: PathBuf::from("out/native/run"),
            snapshot_dir: None,
            events: Events::default(),
            on_quit: None,
            playback: false,
            pace_free: false,
            card_folder: None,
            mirror_dir: None,
            device_folders: None,
            repo_root: None,
            dsp: None,
            runtime_cache_dir: None,
            plusdrive_out_dir: None,
            idle_hold_s: None,
        }
    }
}
