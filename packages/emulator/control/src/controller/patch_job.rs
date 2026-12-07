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

impl Controller {
    /// Build the runtime from a ready pair, make it the running one and apply
    /// the DSP difference to the base. Leaves the controller untouched on error.
    // split: phase 3
    pub(super) fn install_patched_audio(
        &mut self,
        install: PatchInstall,
    ) -> Result<Value, RpcError> {
        let rejected = |m: String| RpcError::new(code::FIRMWARE_REJECTED, m);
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
        let (card_obj, error) = card_for(card.clone()).map_err(&rejected)?;
        let used_card = saved_overlay_applied(card_obj.as_ref(), self.card_synced(card.as_deref()));
        let mut runtime =
            Runtime::new_patched_audio(&bytes, card_obj, &base_sha, &audio).map_err(&rejected)?;
        if used_card {
            // The ready pair was booted under the relaxed contract (see `saved_overlay_applied`).
            runtime.relax_fs_check();
        }
        report["audio"] = runtime.has_audio().into();
        let base_analysis = match &base_bytes {
            Some(base) => Some(Analysis::of(base).map_err(&rejected)?),
            None => None,
        };
        if card
            .as_deref()
            .is_some_and(|image| cards::private_card(image).is_some())
        {
            self.adopt_card_folder(card.as_ref());
        }
        self.engine.loaded = Some(Loaded {
            base: base_bytes,
            base_sha,
            runtime_info: installed_runtime_info(&bytes, &report).map(|mut info| {
                // the status of a coupled load says whether it resumed a checkpoint (`checkpoint.rs`)
                if let Some(resume) = report.get("resume") {
                    info["resume"] = resume.clone();
                }
                info
            }),
            current: bytes,
            card,
            base_analysis: base_analysis.clone(),
            current_analysis: Some(new.clone()),
            pair,
        });
        self.install(runtime, error);
        self.out.set_session(self.out.session().max(1));
        self.emit(EngineEvent::SessionChanged {
            reason: "firmware.load",
        });
        report["dsp"] = match (base_analysis.and_then(|b| b.dsp), new.dsp) {
            (Some(base), Some(new_dsp)) if base != new_dsp && dsp_in_boot => {
                json!({"applied": true, "at": "cold boot", "reason": "the boot ran with the DSP patch"})
            }
            (Some(base), Some(new_dsp)) if base != new_dsp => {
                let diff = firmware::dsp_diff(&base, &new_dsp).map_err(&rejected)?;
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

    /// Install the finished coupled cold boot, or report why not.
    // split: phase 3
    pub(super) fn poll_patch(&mut self) {
        let Some(job) = self.patch_job.as_ref() else {
            return;
        };
        let outcome = match job.done.try_recv() {
            Ok(outcome) => outcome,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("boot worker stopped".into()),
        };
        let job = self.patch_job.take().expect("patch job");
        // The guest reset the machine before it was ready (a module that resets in `init`, the firmware's exception path): boot
        // again on the card as the guest left it. A boot loop is bounded.
        if matches!(&outcome, Err(e) if e == "soft reset") {
            let overlay = job.reset_out.lock().expect("reset overlay").take();
            self.engine.reset_ram = job.keep_out.lock().expect("kept ram").take();
            self.engine.boot_resets += 1;
            if let (Some(overlay), true) = (overlay, self.engine.boot_resets <= 8) {
                self.emit(EngineEvent::CpuReset(CpuReset::DuringBoot {
                    count: self.engine.boot_resets,
                }));
                let PatchInstall {
                    initial_buttons,
                    bytes,
                    card,
                    new,
                    base_sha,
                    base_bytes,
                    report,
                    ..
                } = job.install;
                self.reset_overlay = Some(overlay);
                let mut report = report;
                let reply = job.reply.clone();
                match self.load_patched_coupled(
                    &bytes,
                    &card,
                    &new,
                    &base_sha,
                    &base_bytes,
                    &mut report,
                    "cold",
                    initial_buttons.as_deref(),
                    &reply,
                ) {
                    #[cfg(feature = "sharc")]
                    Ok(CoupledLoad::Started) => {
                        self.patch_job.as_mut().expect("started").flash_boot = job.flash_boot;
                        return;
                    }
                    _ => {
                        let _ = reply.send(Err(RpcError::new(
                            code::GUEST_FAULT,
                            "boot loop: the restart failed",
                        )));
                        return;
                    }
                }
            }
        }
        let seconds = job.started.elapsed().as_secs_f64();
        let result = match outcome {
            Err(e) if e == "cancelled" => Err(RpcError::new(code::CANCELLED, "cancelled")),
            Err(e) => Err(RpcError::new(code::GUEST_FAULT, e)),
            Ok(booted) => {
                self.engine.boot_resets = 0;
                let mut install = job.install;
                install.report["boot"] = json!({
                    "icount": booted.icount, "frames": booted.frames,
                    "wall_seconds": booted.wall_seconds,
                    "dsp_start_seconds": booted.dsp_start_seconds,
                });
                if let Some(waited) = booted.waited_seconds {
                    // Another process booted this entry; this load restores it, as a cache hit.
                    if let Some(pair) = install.audio.snapshot.parent() {
                        SnapshotStore::used(pair);
                    }
                    install.report["boot_wait"] = json!({"seconds": waited, "restored": true});
                    install.report["start_used"] = "snapshot-cache".into();
                    install.report["cache_hit"] = true.into();
                    install.report["snapshot_ok"] = true.into();
                    install.report["resume"]["hit"] = true.into();
                    install.report["resume"]["kind"] = "ready".into();
                    install.report["resume"]["reason"] = "waited".into();
                    // The waited-for pair is unusable (gone, evicted, torn): boot cold, as a bad cache hit does.
                    let again = (
                        install.initial_buttons.clone(),
                        install.bytes.clone(),
                        install.card.clone(),
                        install.new.clone(),
                        install.base_sha.clone(),
                        install.base_bytes.clone(),
                        install.report.clone(),
                        install.audio.snapshot.parent().map(Path::to_path_buf),
                    );
                    match self.install_patched_audio(install) {
                        Err(e) => {
                            let (buttons, bytes, card, new, base_sha, base_bytes, mut report, pair) =
                                again;
                            report["cache_note"] =
                                format!("waited-for pair unusable: {}", e.message).into();
                            if let Some(pair) = pair {
                                discard_pair(&pair);
                            }
                            let reply = job.reply.clone();
                            match self.load_patched_coupled(
                                &bytes,
                                &card,
                                &new,
                                &base_sha,
                                &base_bytes,
                                &mut report,
                                "cold",
                                buttons.as_deref(),
                                &reply,
                            ) {
                                #[cfg(feature = "sharc")]
                                Ok(CoupledLoad::Started) => {
                                    self.patch_job.as_mut().expect("started").flash_boot =
                                        job.flash_boot;
                                    return;
                                }
                                Ok(_) => Err(RpcError::new(
                                    code::GUEST_FAULT,
                                    "the cold boot after an unusable waited-for pair did not start",
                                )),
                                Err(e) => Err(e),
                            }
                        }
                        done => done,
                    }
                } else {
                    self.install_patched_audio(install)
                }
            }
        };
        let installed = result.is_ok();
        if installed {
            self.engine.install_flash_boot(job.flash_boot);
        }
        let cancelled = matches!(&result, Err(e) if e.code == code::CANCELLED);
        self.emit(EngineEvent::FirmwareBootLoaded {
            ok: result.is_ok(),
            seconds,
            cancelled,
            error: result.as_ref().err().map(|e| e.message.clone()),
        });
        let _ = job.reply.send(result.map(|mut report| {
            report["seconds"] = seconds.into();
            self.envelope(report)
        }));
        // The old runtime kept stepping while the boot ran on its worker. A step or run-until job in flight has its target counted
        // on that runtime (`icount + n`): left alone, it would run the new runtime up to that count, a number of instructions that
        // depends on how far the old runtime had got when the boot finished (host timing). End it at the install instead, so every
        // run starts the new runtime at the same instruction.
        if installed
            && matches!(
                self.engine.job.as_ref().map(|j| &j.kind),
                Some(JobKind::Steps { .. } | JobKind::Until(_))
            )
        {
            self.finish_job(Ok(json!({"runtime_replaced": true})));
        }
    }
}
