//! A patched main booted with DSP audio on a worker thread: what it installs once the ready pair exists, how far the boot got and
//! how it ended.
//!
//! The worker's thread is the plumbing's: it takes the store's boot lock and publishes the pair the boot staged. The engine fills
//! the thread with moved data ([`ColdBoot`]) and takes the outcome back (`end_patch_boot`).

use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering},
    },
    time::Instant,
};

use super::*;

mod finish;
#[cfg(feature = "sharc")]
mod worker;

pub use finish::PatchPoll;

pub const PHASE_DSP: u8 = 0;

pub const PHASE_COLDFIRE: u8 = 1;

#[cfg_attr(not(feature = "sharc"), allow(dead_code))]
const PHASE_STARTING: u8 = 2;

/// The boot waits for another process's boot of the same entry (and restores it, or takes the boot over when that holder stalls).
pub const PHASE_WAITING: u8 = 3;

/// Most guest resets before ready that a coupled boot follows.
const BOOT_RESET_LIMIT: u32 = 8;

/// Everything `install_patched_audio` needs once the ready pair exists.
pub struct PatchInstall {
    pub initial_buttons: Option<Vec<(u8, bool)>>,
    pub bytes: Vec<u8>,
    pub card: Option<PathBuf>,
    pub new: Analysis,
    pub base_sha: String,
    pub base_bytes: Option<Vec<u8>>,
    /// The launch options with the snapshot and DSP state of this MAIN.
    pub audio: AudioOptions,
    pub report: Value,
    /// The cold boot ran with the DSP patch already applied: the saved DSP state has it.
    pub dsp_in_boot: bool,
    pub pair: Option<PairInputs>,
}

/// What a finished coupled cold boot reports.
pub struct PatchBooted {
    pub icount: u64,
    pub frames: usize,
    pub wall_seconds: f64,
    pub dsp_start_seconds: f64,
    pub dsp_start_reused: bool,
    /// Seconds this load waited for another process's boot of the same entry; set when it restored that entry instead of booting.
    pub waited_seconds: Option<f64>,
}

/// The engine's side of a coupled boot in flight.
pub(super) struct PatchBoot {
    ticket: Ticket,
    cancel: Arc<AtomicBool>,
    started: Instant,
    /// Instruction count of the running boot, stored by the worker's progress callback.
    /// It restarts at 0 when a soft reset reboots the job, so a client counts any change as progress.
    progress: Arc<AtomicU64>,
    /// Estimated boot fraction 0..1 (`f64` bits), stored with `progress`.
    fraction: Arc<AtomicU64>,
    /// The boot phase: `PHASE_DSP`, `PHASE_COLDFIRE`, `PHASE_WAITING`, or `PHASE_STARTING` before the first callback.
    phase: Arc<AtomicU8>,
    /// While `PHASE_WAITING`: how far the other process's boot has advanced (a count that grows while it does), else 0.
    holder_advance: Arc<AtomicU64>,
    install: PatchInstall,
    /// The worker's outcome, once the thread is running (`poll_patch` takes it).
    done: Option<std::sync::mpsc::Receiver<Result<PatchBooted, String>>>,
    pub(super) flash_boot: Option<FlashBoot>,
    /// The card writes of a boot that ended in a soft reset (see `digi_coupled::cold::SOFT_RESET`).
    reset_out: Arc<Mutex<Option<Vec<emmc_card::CardOverlaySector>>>>,
    /// The kept RAM range of a boot that ended in a soft reset (see `digi_coupled::cold::KeepRam`).
    keep_out: Arc<Mutex<Option<Vec<u8>>>>,
}

/// How far the running coupled boot is.
pub struct PatchStatus {
    pub phase: u8,
    /// The card image the boot runs on.
    pub card: Option<PathBuf>,
    pub fraction: f64,
    pub icount: u64,
    /// While `PHASE_WAITING`: how far the other process's boot has advanced.
    pub holder_advance: u64,
    pub elapsed: f64,
}

/// A coupled boot that has ended: the request it answers and how long it ran.
pub struct PatchEnded {
    pub ticket: Ticket,
    pub seconds: f64,
    /// The guest's flash, published when the install succeeds.
    pub flash_boot: Option<FlashBoot>,
}

/// What follows a coupled boot.
pub enum PatchNext {
    /// The guest reset before ready: boot again with the card as the guest left it (`reset_overlay`).
    Reboot(PatchInstall),
    /// The ready pair exists: install it. `waited` is set when another process booted it.
    Install {
        install: PatchInstall,
        waited: Option<f64>,
    },
    Failed(EngineError),
}

impl Engine {
    /// Whether a coupled boot runs on its worker.
    pub fn patch_booting(&self) -> bool {
        self.patch.is_some()
    }

    pub fn patch_status(&self) -> Option<PatchStatus> {
        self.patch.as_ref().map(|boot| PatchStatus {
            phase: boot.phase.load(Ordering::Relaxed),
            card: boot.install.card.clone(),
            fraction: f64::from_bits(boot.fraction.load(Ordering::Relaxed)),
            icount: boot.progress.load(Ordering::Relaxed),
            holder_advance: boot.holder_advance.load(Ordering::Relaxed),
            elapsed: boot.started.elapsed().as_secs_f64(),
        })
    }

    /// Ask the coupled boot to stop at its next chunk; false when none runs. The boot stays until the plumbing takes its outcome.
    pub fn cancel_patch(&self) -> bool {
        match &self.patch {
            Some(boot) => {
                boot.cancel.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    /// A boot that followed a reset or an unusable pair started: it publishes the guest's flash when it is ready.
    #[cfg(feature = "sharc")]
    pub fn carry_flash_boot(&mut self, flash_boot: Option<FlashBoot>) {
        if let Some(boot) = self.patch.as_mut() {
            boot.flash_boot = flash_boot;
        }
    }

    /// Stop the coupled boot and forget it (the host is going away); its ticket.
    pub fn drop_patch(&mut self) -> Option<Ticket> {
        self.patch.take().map(|boot| {
            boot.cancel.store(true, Ordering::Relaxed);
            boot.ticket
        })
    }

    /// Build the runtime from a ready pair, make it the running one and apply the DSP difference to the base. Leaves the engine
    /// untouched on error. `synced` says the card comes from a synced card folder.
    pub fn install_patched_audio(
        &mut self,
        install: PatchInstall,
        synced: bool,
    ) -> EngineResult<Value> {
        let PatchInstall {
            bytes,
            card,
            new,
            base_sha,
            base_bytes,
            audio,
            mut report,
            dsp_in_boot,
            initial_buttons: _,
            pair,
        } = install;
        let (card_obj, error) = crate::card_for(card.clone()).map_err(EngineError::rejected)?;
        let used_card = saved_overlay_applied(card_obj.as_ref(), synced);
        let mut runtime = Runtime::new_patched_audio(&bytes, card_obj, &base_sha, &audio)
            .map_err(EngineError::rejected)?;
        if let Some(dir) = std::env::var_os("DIGI_LINK_SHADOW") {
            // the link responder's fidelity proof: it answers the same frames as the SHARC+ peer and every reply is compared
            let image = self
                .dsp_link_image(&bytes, base_bytes.as_deref(), &base_sha)
                .map_err(EngineError::rejected)?;
            runtime
                .shadow_link_peer(image.window_rows, image.bases, Path::new(&dir))
                .map_err(EngineError::rejected)?;
        }
        if used_card {
            // The ready pair was booted under the relaxed contract (see `saved_overlay_applied`).
            runtime.relax_fs_check();
        }
        report["audio"] = runtime.has_audio().into();
        let base_analysis = match &base_bytes {
            Some(base) => Some(Analysis::of(base).map_err(EngineError::rejected)?),
            None => None,
        };
        self.loaded = Some(Loaded {
            base: base_bytes,
            base_sha,
            runtime_info: installed_runtime_info(&bytes, &report).map(|mut info| {
                // the status of a coupled load says whether it resumed a checkpoint (`checkpoint.rs`)
                if let Some(resume) = report.get("resume") {
                    info["resume"] = resume.clone();
                }
                info
            }),
            current: HashedImage::new(bytes),
            card: card.clone(),
            base_analysis: base_analysis.clone(),
            current_analysis: Some(new.clone()),
            pair,
        });
        self.install(runtime, error);
        self.note_install(InstalledAs::PatchedPair, card);
        self.emit(EngineEvent::SessionStarted {
            reason: "firmware.load",
        });
        report["dsp"] = match (base_analysis.and_then(|b| b.dsp), new.dsp) {
            (Some(base), Some(new_dsp)) if base != new_dsp && dsp_in_boot => {
                json!({"applied": true, "at": "cold boot", "reason": "the boot ran with the DSP patch"})
            }
            (Some(base), Some(new_dsp)) if base != new_dsp => {
                let diff = firmware::dsp_diff(&base, &new_dsp).map_err(EngineError::rejected)?;
                self.inject_diff(diff)?
            }
            (Some(_), Some(_)) => {
                json!({"applied": false, "reason": "the DSP section is the base's"})
            }
            _ => json!({
                "applied": false,
                "reason": "the base .syx is not known, so the DSP difference cannot be computed",
            }),
        };
        Ok(report)
    }

    /// The coupled boot's worker has reported. A guest reset before ready asks for another boot (the card as the guest left it is in
    /// `reset_overlay`, the kept RAM in `reset_ram`) up to a bound; a finished boot hands over its install.
    pub fn end_patch_boot(
        &mut self,
        outcome: Result<PatchBooted, String>,
    ) -> Option<(PatchEnded, PatchNext)> {
        let boot = self.patch.take()?;
        let ended = |boot: &PatchBoot| (boot.ticket, boot.started.elapsed().as_secs_f64());
        // The guest reset the machine before it was ready (a module that resets in `init`, the firmware's exception path): boot
        // again on the card as the guest left it. A boot loop is bounded.
        if matches!(&outcome, Err(e) if e == "soft reset") {
            let overlay = boot.reset_out.lock().expect("reset overlay").take();
            self.reset_ram = boot.keep_out.lock().expect("kept ram").take();
            self.boot_resets += 1;
            if let (Some(overlay), true) = (overlay, self.boot_resets <= BOOT_RESET_LIMIT) {
                self.emit(EngineEvent::CpuReset(CpuReset::DuringBoot {
                    count: self.boot_resets,
                }));
                self.reset_overlay = Some(overlay);
                let (ticket, seconds) = ended(&boot);
                return Some((
                    PatchEnded {
                        ticket,
                        seconds,
                        flash_boot: boot.flash_boot,
                    },
                    PatchNext::Reboot(boot.install),
                ));
            }
        }
        let (ticket, seconds) = ended(&boot);
        let next = match outcome {
            Err(e) if e == "cancelled" => {
                PatchNext::Failed(EngineError::new(ErrorKind::Cancelled, "cancelled"))
            }
            Err(e) => PatchNext::Failed(EngineError::new(ErrorKind::GuestFault, e)),
            Ok(booted) => {
                self.boot_resets = 0;
                let mut install = boot.install;
                install.report["boot"] = json!({
                    "icount": booted.icount, "frames": booted.frames,
                    "wall_seconds": booted.wall_seconds,
                    "dsp_start_seconds": booted.dsp_start_seconds,
                    "dsp_start_reused": booted.dsp_start_reused,
                });
                if let Some(waited) = booted.waited_seconds {
                    // Another process booted this entry; this load restores it, as a cache hit.
                    install.report["boot_wait"] = json!({"seconds": waited, "restored": true});
                    install.report["start_used"] = "snapshot-cache".into();
                    install.report["cache_hit"] = true.into();
                    install.report["snapshot_ok"] = true.into();
                    install.report["resume"]["hit"] = true.into();
                    install.report["resume"]["kind"] = "ready".into();
                    install.report["resume"]["reason"] = "waited".into();
                }
                PatchNext::Install {
                    install,
                    waited: booted.waited_seconds,
                }
            }
        };
        Some((
            PatchEnded {
                ticket,
                seconds,
                flash_boot: boot.flash_boot,
            },
            next,
        ))
    }

    /// The old runtime kept stepping while the boot ran on its worker. A step or run-until job in flight has its target counted
    /// on that runtime (`icount + n`): left alone, it would run the new runtime up to that count, a number of instructions that
    /// depends on how far the old runtime had got when the boot finished (host timing). Whether such a job is in flight, to end it
    /// at the install instead, so every run starts the new runtime at the same instruction.
    pub fn stepping_job_in_flight(&self) -> bool {
        matches!(
            self.job.as_ref().map(|j| &j.kind),
            Some(JobKind::Steps { .. } | JobKind::Until(_))
        )
    }
}

/// The DSP difference a coupled cold boot applies to raw reset state: `None` when the DSP section is the base's (or the base is
/// not known), so the boot restores the idle state unchanged.
#[cfg(feature = "sharc")]
pub fn dsp_boot_patch(
    base_bytes: Option<&[u8]>,
    new: &Analysis,
) -> Result<Option<sharc_peer::dsp_patch::DspPatch>, String> {
    if let (Some(base), Some(new_dsp)) = (
        base_bytes
            .and_then(|b| Analysis::of(b).ok())
            .and_then(|a| a.dsp),
        new.dsp.as_ref(),
    ) && base != *new_dsp
    {
        return Ok(Some(firmware::dsp_diff(&base, new_dsp)?.patch));
    }
    Ok(None)
}

/// What a boot that follows a soft reset starts from: the card as the guest left it and the RAM the model keeps.
#[cfg(feature = "sharc")]
pub struct ColdState {
    pub overlay: Option<Vec<emmc_card::CardOverlaySector>>,
    /// The kept RAM, when it holds anything but zeros.
    pub ram: Option<Vec<u8>>,
    /// `(base, bytes)` of the kept range from the device file.
    pub keep_range: Option<(u32, u32)>,
}

/// Everything the coupled cold boot starts from, besides the install it ends in.
#[cfg(feature = "sharc")]
pub struct CoupledBoot {
    pub install: PatchInstall,
    pub image: PathBuf,
    pub cold_idle: PathBuf,
    pub cold_state: Option<PathBuf>,
    pub boot_patch: Option<sharc_peer::dsp_patch::DspPatch>,
    pub state: ColdState,
    /// `DIGI_COLD_RELAX_FS` is set.
    pub relax_env: bool,
    pub synced: bool,
    pub start: Start,
    /// A directory the boot writes the pair into; the plumbing publishes it.
    pub staging: PathBuf,
}

/// The cold boot of the worker thread, as moved data.
#[cfg(feature = "sharc")]
pub struct ColdBoot {
    cancel: Arc<AtomicBool>,
    bytes: Vec<u8>,
    card: Option<PathBuf>,
    base_sha: String,
    inputs: digi_coupled::cold::ColdInputs,
    reset_overlay: Option<Vec<emmc_card::CardOverlaySector>>,
    synced: bool,
    staging: PathBuf,
    progress: Arc<AtomicU64>,
    fraction: Arc<AtomicU64>,
    phase: Arc<AtomicU8>,
    holder_advance: Arc<AtomicU64>,
    forced_fresh: bool,
}

#[cfg(feature = "sharc")]
impl ColdBoot {
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    /// A boot that applies this card's overlay or kept RAM, or is asked cold, is not another process's boot to wait for: it claims no
    /// lock and never restores a pair. (A patched DSP's `cold_state` is only an input of the key, not a force.)
    pub fn forced_fresh(&self) -> bool {
        self.forced_fresh
    }

    /// The claim looked at another process's boot of the entry, which has advanced to `advance`.
    pub fn waiting_for_holder(&self, advance: u64) {
        self.holder_advance.store(advance, Ordering::Relaxed);
        self.phase.store(PHASE_WAITING, Ordering::Relaxed);
    }

    /// The claim ended: this boot runs itself (a waiting boot that restored the entry never calls `run`).
    pub fn claim_ended(&self) {
        self.holder_advance.store(0, Ordering::Relaxed);
        self.phase.store(PHASE_STARTING, Ordering::Relaxed);
    }

    /// Where the boot stages its pair.
    pub fn staging(&self) -> &std::path::Path {
        &self.staging
    }

    /// Boot to ready into the staging directory: build the card, then run the cold boot. A failed boot leaves the staging directory
    /// to the caller.
    pub fn run(mut self, on_progress: &dyn Fn()) -> Result<PatchBooted, String> {
        let (mut card_obj, _) = crate::card_for(self.card.take())?;
        // A card with saved writes was used before: the firmware skips its filesystem check (see `saved_overlay_applied`).
        self.inputs.relax_fs_check |= saved_overlay_applied(card_obj.as_ref(), self.synced);
        if let Some(sectors) = &self.reset_overlay {
            // A guest with no card file still writes to the default blank card: lay its writes over a new one,
            // or a soft reset loses them (an upload then a RESTART booted on an empty store).
            let card = card_obj.get_or_insert_with(Default::default);
            apply_overlay_sectors(card, sectors)?;
        }
        let (progress, fraction, phase) = (&self.progress, &self.fraction, &self.phase);
        let report = digi_coupled::cold::boot_patched_to_ready(
            &self.bytes,
            card_obj,
            &self.base_sha,
            &self.inputs,
            &self.staging,
            &self.cancel,
            |p| {
                on_progress();
                progress.store(p.icount, Ordering::Relaxed);
                fraction.store(p.fraction.to_bits(), Ordering::Relaxed);
                let code = match p.phase {
                    digi_coupled::cold::ColdPhase::Dsp => PHASE_DSP,
                    digi_coupled::cold::ColdPhase::ColdFire => PHASE_COLDFIRE,
                };
                phase.store(code, Ordering::Relaxed);
            },
        )?;
        Ok(PatchBooted {
            icount: report.icount,
            frames: report.frames,
            wall_seconds: report.wall_seconds,
            dsp_start_seconds: report.dsp_start_seconds,
            dsp_start_reused: report.dsp_start_reused,
            waited_seconds: None,
        })
    }
}

#[cfg(feature = "sharc")]
impl Engine {
    /// What a boot that follows a soft reset starts from, taken from the engine (a later load starts clean): the card writes and
    /// the kept RAM of the run that asked for the reset, and the device's keep range.
    pub fn take_cold_state(&mut self, base_sha: &str) -> ColdState {
        let overlay = self.reset_overlay.take();
        let ram = self.reset_ram.take().filter(|r| r.iter().any(|b| *b != 0));
        let keep_range = plusdrive_format::device_profile::Registry::load()
            .ok()
            .and_then(|reg| {
                reg.identify(base_sha)
                    .ok()
                    .and_then(|(device, _)| device.keep_ram)
            });
        ColdState {
            overlay,
            ram,
            keep_range,
        }
    }

    /// Start the coupled cold boot's worker: the engine keeps the boot's state, the caller gets the thread's data and the ticket the
    /// request is answered under.
    pub(super) fn start_patch_boot(&mut self, plan: CoupledBoot) -> (Ticket, ColdBoot) {
        let CoupledBoot {
            install,
            image,
            cold_idle,
            cold_state,
            boot_patch,
            state,
            relax_env,
            synced,
            start,
            staging,
        } = plan;
        let ColdState {
            overlay: reset_overlay,
            ram: reset_ram,
            keep_range,
        } = state;
        let reset_out = Arc::new(Mutex::new(None));
        let keep_out = Arc::new(Mutex::new(None));
        let keep_ram = keep_range.map(|(base, size)| digi_coupled::cold::KeepRam {
            base,
            bytes: size,
            input: reset_ram.clone().unwrap_or_default(),
            out: keep_out.clone(),
        });
        let forced_fresh = start == Start::Cold
            || reset_overlay.is_some()
            || keep_ram.as_ref().is_some_and(|k| !k.input.is_empty());
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU64::new(0));
        let fraction = Arc::new(AtomicU64::new(0f64.to_bits()));
        let phase = Arc::new(AtomicU8::new(PHASE_STARTING));
        let holder_advance = Arc::new(AtomicU64::new(0));
        let inputs = digi_coupled::cold::ColdInputs {
            initial_buttons: install.initial_buttons.clone().unwrap_or_default(),
            deliver_exceptions: self.deliver_exceptions,
            image,
            cold_idle,
            cold_state,
            dsp_patch: boot_patch,
            // DIGI_DSP_INIT_CACHE=0: every boot runs a changed DSP from raw reset (to measure or prove that start)
            dsp_init: std::env::var_os("DIGI_DSP_INIT_CACHE")
                .is_none_or(|v| v != "0")
                .then(|| {
                    Arc::new(crate::stored_files::StoredFiles::new(self.store.clone()))
                        as Arc<dyn sharc_peer::dsp_init::DspInitStore>
                }),
            relax_fs_check: reset_overlay.is_some() || relax_env,
            after_soft_reset: reset_overlay.is_some(),
            reset_out: Some(reset_out.clone()),
            keep_ram,
        };
        let boot = ColdBoot {
            cancel: cancel.clone(),
            bytes: install.bytes.clone(),
            card: install.card.clone(),
            base_sha: install.base_sha.clone(),
            inputs,
            reset_overlay,
            synced,
            staging,
            progress: progress.clone(),
            fraction: fraction.clone(),
            phase: phase.clone(),
            holder_advance: holder_advance.clone(),
            forced_fresh,
        };
        let ticket = self.mint_ticket();
        self.patch = Some(PatchBoot {
            ticket,
            cancel,
            started: Instant::now(),
            progress,
            fraction,
            phase,
            holder_advance,
            install,
            done: None,
            flash_boot: None,
            reset_out,
            keep_out,
        });
        (ticket, boot)
    }
}
