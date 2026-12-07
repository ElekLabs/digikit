//! A card built and booted on a worker thread: its data, the thread body and installing what it built.

use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Instant,
};

use super::*;
use crate::cards::{self, CardPaths};

/// What a finished card job hands to the controller.
pub struct CardReady {
    pub paths: CardPaths,
    pub samples: usize,
    /// The ready snapshot and DSP state, when the app has coupled audio.
    pub ready: Option<(PathBuf, PathBuf)>,
    pub card_cached: bool,
    pub ready_cached: bool,
    pub build_seconds: f64,
    pub boot_seconds: f64,
}

/// The card build in flight: its worker's status and outcome.
pub struct CardBuild {
    status: Arc<Mutex<Value>>,
    done: mpsc::Receiver<Result<CardReady, String>>,
    cancel: Arc<AtomicBool>,
    started: Instant,
    syx: Vec<u8>,
}

impl CardBuild {
    /// The worker's status with the wall seconds it has run.
    pub fn status(&self) -> Value {
        let mut status = self.status.lock().map(|s| s.clone()).unwrap_or(Value::Null);
        status["wall_seconds"] = self.started.elapsed().as_secs_f64().into();
        status
    }

    /// Seconds the build has run.
    pub fn elapsed(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// Ask the worker to stop at its next check.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// The worker's outcome once it has reported (`None` while it runs).
    pub fn poll(&self) -> Option<Result<CardReady, String>> {
        match self.done.try_recv() {
            Ok(outcome) => Some(outcome),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err("card worker stopped".into())),
        }
    }
}

fn set_status(status: &Mutex<Value>, value: Value) {
    if let Ok(mut slot) = status.lock() {
        *slot = value;
    }
}

/// Build the card of `dir` and its ready state; runs on a worker thread.
fn run_card_job(
    syx: Vec<u8>,
    dir: PathBuf,
    run_dir: PathBuf,
    options: LoadOptions,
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
    let mut boot_seconds = 0.0;
    let mut ready = None;
    // Zero DSP has no DSP image and no card ready pair: the runtime restores
    // the base snapshot and attaches the card on the ColdFire side only.
    if let Some(audio) = options.audio().filter(|a| !a.zero) {
        if ready_cached {
            set_status(
                status,
                json!({"state": "working", "phase": "restoring", "message": "Restoring the cached ready state", "fraction": 0.95}),
            );
        } else {
            boot_seconds = crate::boot_card_ready(
                &syx,
                &paths.image,
                &paths.ready,
                audio,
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

impl Engine {
    /// Start building the card of the +Drive folder `dir` for the loaded firmware on a worker thread, and its ready state. `auto_no`:
    /// press NO once the runtime it installs is ready.
    pub fn start_card_build(
        &mut self,
        host: &dyn LoadHost,
        dir: &Path,
        auto_no: bool,
    ) -> EngineResult<CardBuild> {
        if self
            .loaded
            .as_ref()
            .and_then(|l| l.card.as_deref())
            .is_some_and(|image| cards::private_card(image).is_some())
        {
            return Err(EngineError::bad_params(
                "this session has a private card; close it before loading another card",
            ));
        }
        if self.job_running() || self.patch_booting() {
            return Err(host.busy(self, ""));
        }
        let loaded = self.loaded.as_ref().ok_or_else(EngineError::no_firmware)?;
        let syx = loaded
            .base
            .clone()
            .unwrap_or_else(|| loaded.current.clone());
        plusdrive_format::Dt2Seed::from_syx(&syx).map_err(|e| {
            EngineError::rejected(format!("not a DT2 1.16 firmware: {e}"))
        })?;
        let status = Arc::new(Mutex::new(
            json!({"state": "working", "phase": "scanning", "fraction": 0.0}),
        ));
        let cancel = Arc::new(AtomicBool::new(false));
        let (done_tx, done) = mpsc::channel();
        let (worker_status, worker_cancel) = (status.clone(), cancel.clone());
        let (worker_syx, run_dir, options) = (
            syx.clone(),
            self.paths.run_dir.clone(),
            self.load_options(),
        );
        let worker_dir = dir.to_path_buf();
        thread::Builder::new()
            .name("digi-card".into())
            .spawn(move || {
                let result = run_card_job(
                    worker_syx,
                    worker_dir,
                    run_dir,
                    options,
                    &worker_status,
                    &worker_cancel,
                );
                let _ = done_tx.send(result);
            })
            .map_err(|e| EngineError::io(format!("card thread: {e}")))?;
        self.set_auto_no(auto_no);
        Ok(CardBuild {
            status,
            done,
            cancel,
            started: Instant::now(),
            syx,
        })
    }

    /// Install the finished card's runtime and report it. `name` is what the UI calls the card; `sync`: the firmware's changes are
    /// written back to its folder on quit. The host settles its own state for the install after this returns.
    pub fn finish_card_build(
        &mut self,
        build: &CardBuild,
        ready: CardReady,
        name: &str,
        sync: bool,
    ) -> Result<Value, String> {
        let seconds = build.elapsed();
        let mount = CardMount {
            image: ready.paths.image.clone(),
            ready: ready.ready.clone(),
        };
        let has_audio = self.install_card(&build.syx, mount, sync)?;
        Ok(json!({
            "state": "ready", "phase": "ready", "message": "Card ready", "fraction": 1.0,
            "key": ready.paths.key, "name": name, "card": ready.paths.image.display().to_string(),
            "samples": ready.samples, "audio": has_audio,
            "card_cached": ready.card_cached, "ready_cached": ready.ready_cached,
            "build_seconds": ready.build_seconds, "boot_seconds": ready.boot_seconds,
            "seconds": seconds,
        }))
    }
}
