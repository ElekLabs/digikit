//! A patched main booted on a worker thread: the load it asked for, what it installs and how far the boot got.

use super::*;

/// What `load_patched_coupled` did.
pub(super) enum CoupledLoad {
    /// Installed now (a cached ready pair).
    #[cfg(feature = "sharc")]
    Done,
    /// A worker is cold booting; the reply comes when it is ready.
    #[cfg(feature = "sharc")]
    Started,
    /// No coupled inputs for this base; the ColdFire-only path takes over.
    Unavailable(String),
}

/// Everything `install_patched_audio` needs once the ready pair exists.
pub(super) struct PatchInstall {
    pub(super) initial_buttons: Option<InitialButtons>,
    pub(super) bytes: Vec<u8>,
    pub(super) card: Option<PathBuf>,
    pub(super) new: Analysis,
    pub(super) base_sha: String,
    pub(super) base_bytes: Option<Vec<u8>>,
    /// The launch options with the snapshot and DSP state of this MAIN.
    pub(super) audio: AudioOptions,
    pub(super) report: Value,
    /// The cold boot ran with the DSP patch already applied: the saved DSP state has it.
    pub(super) dsp_in_boot: bool,
    pub(super) pair: Option<PairInputs>,
}

/// What a finished coupled cold boot reports.
pub(super) struct PatchBooted {
    pub(super) icount: u64,
    pub(super) frames: usize,
    pub(super) wall_seconds: f64,
    pub(super) dsp_start_seconds: f64,
    /// Seconds this load waited for another process's boot of the same entry; set when it restored that entry instead of booting.
    pub(super) waited_seconds: Option<f64>,
}

pub(super) const PHASE_DSP: u8 = 0;

pub(super) const PHASE_COLDFIRE: u8 = 1;

#[cfg(feature = "sharc")]
pub(super) const PHASE_STARTING: u8 = 2;

pub(super) struct PatchJob {
    pub(super) done: mpsc::Receiver<Result<PatchBooted, String>>,
    pub(super) cancel: Arc<AtomicBool>,
    pub(super) reply: RpcReply,
    pub(super) started: Instant,
    /// Instruction count of the running boot, stored by the worker's progress callback.
    /// It restarts at 0 when a soft reset reboots the job, so a client counts any change as progress.
    pub(super) progress: Arc<AtomicU64>,
    /// Estimated boot fraction 0..1 (`f64` bits), stored with `progress`.
    pub(super) fraction: Arc<AtomicU64>,
    /// The boot phase: `PHASE_DSP`, `PHASE_COLDFIRE`, or `PHASE_STARTING` before the first callback.
    pub(super) phase: Arc<AtomicU8>,
    pub(super) install: PatchInstall,
    pub(super) flash_boot: Option<FlashBoot>,
    /// The card writes of a boot that ended in a soft reset (see `digi_coupled::cold::SOFT_RESET`).
    pub(super) reset_out: Arc<Mutex<Option<Vec<emmc_card::CardOverlaySector>>>>,
    /// The kept RAM range of a boot that ended in a soft reset (see `digi_coupled::cold::KeepRam`).
    pub(super) keep_out: Arc<Mutex<Option<Vec<u8>>>>,
}
