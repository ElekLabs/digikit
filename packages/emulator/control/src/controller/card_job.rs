//! A card built and booted on a worker thread: its data and the thread body.

use super::*;

/// What a finished card job hands to the controller.
pub(super) struct CardReady {
    pub(super) paths: CardPaths,
    pub(super) samples: usize,
    /// The ready snapshot and DSP state, when the app has coupled audio.
    pub(super) ready: Option<(PathBuf, PathBuf)>,
    pub(super) card_cached: bool,
    pub(super) ready_cached: bool,
    pub(super) build_seconds: f64,
    pub(super) boot_seconds: f64,
}

pub(super) struct CardJob {
    pub(super) status: Arc<Mutex<Value>>,
    pub(super) done: mpsc::Receiver<Result<CardReady, String>>,
    pub(super) cancel: Arc<AtomicBool>,
    pub(super) reply: Option<RpcReply>,
    pub(super) started: Instant,
    pub(super) syx: Vec<u8>,
    /// What the UI calls the card (the chosen folder's name).
    pub(super) name: String,
    /// The folder the card is built from, and `sync`: write the firmware's changes back to it on quit.
    pub(super) dir: PathBuf,
    pub(super) sync: bool,
    pub(super) export_out: Option<PathBuf>,
}

fn set_status(status: &Mutex<Value>, value: Value) {
    if let Ok(mut slot) = status.lock() {
        *slot = value;
    }
}

/// Build the card of `dir` and its ready state; runs on a worker thread.
pub(super) fn run_card_job(
    syx: Vec<u8>,
    dir: PathBuf,
    run_dir: PathBuf,
    audio: Option<AudioOptions>,
    status: &Mutex<Value>,
    cancel: &AtomicBool,
) -> Result<CardReady, String> {
    let started = Instant::now();
    set_status(
        status,
        json!({"state": "working", "phase": "scanning", "message": "Reading the +Drive folder", "fraction": 0.0}),
    );
    let files = cards::list_files(&dir)?;
    let (paths, card_cached, total) =
        cards::ensure_card("dt2", &run_dir, &syx, &dir, &files, |done, total| {
            set_status(
                status,
                json!({
                    "state": "working", "phase": "building",
                    "message": format!("Building the card ({done}/{total} files)"),
                    "fraction": 0.1 * done as f64 / total.max(1) as f64,
                    "done": done, "total": total,
                }),
            );
        })?;
    let build_seconds = started.elapsed().as_secs_f64();
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".into());
    }
    let ready_cached = paths.ready_cached();
    #[allow(unused_mut)] // assigned only with the sharc feature
    let mut boot_seconds = 0.0;
    let mut ready = None;
    // Zero DSP has no DSP image and no card ready pair: the runtime restores
    // the base snapshot and attaches the card on the ColdFire side only.
    if let Some(audio) = audio.as_ref().filter(|a| !a.zero) {
        if ready_cached {
            set_status(
                status,
                json!({"state": "working", "phase": "restoring", "message": "Restoring the cached ready state", "fraction": 0.95}),
            );
        } else {
            #[cfg(feature = "sharc")]
            {
                let image = std::fs::canonicalize(&audio.image)
                    .map_err(|e| format!("DSP image {}: {e}", audio.image.display()))?;
                let cold_idle = image
                    .parent()
                    .map(|parent| parent.join("cold-idle.dsp"))
                    .filter(|path| path.is_file())
                    .ok_or("cold-idle.dsp not found next to the DSP image (run `mise run emu:ready -- dt2` once)")?;
                let card = elektron_native_boot::card_file::card_from_image(&paths.image)?;
                let boot_started = Instant::now();
                digi_coupled::cold::boot_to_ready(
                    &syx,
                    card,
                    &digi_coupled::cold::ColdInputs {
                        initial_buttons: Vec::new(),
                        deliver_exceptions: false,
                        image,
                        cold_idle,
                        cold_state: None,
                        dsp_patch: None,
                        relax_fs_check: false,
                        reset_out: None,
                        keep_ram: None,
                    },
                    &paths.ready,
                    cancel,
                    |progress| {
                        set_status(
                            status,
                            json!({
                                "state": "working", "phase": "booting",
                                "message": format!(
                                    "Booting the Digitakt II with the card ({:.0}%)",
                                    100.0 * (0.1 + 0.85 * progress.fraction)
                                ),
                                "fraction": 0.1 + 0.85 * progress.fraction,
                                "icount": progress.icount, "wall_seconds": progress.wall_seconds,
                            }),
                        );
                    },
                )?;
                boot_seconds = boot_started.elapsed().as_secs_f64();
            }
            #[cfg(not(feature = "sharc"))]
            {
                let _ = audio;
                return Err("this build has no coupled audio to boot the card with".into());
            }
        }
        ready = Some((paths.snapshot(), paths.dsp_state()));
    }
    Ok(CardReady {
        paths,
        samples: total,
        ready,
        card_cached,
        ready_cached,
        build_seconds,
        boot_seconds,
    })
}
