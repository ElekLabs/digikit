//! Booting a patched main with DSP audio on a worker thread, and the build without a coupled DSP.

use super::*;

impl Controller {
    /// A patched MAIN with DSP audio. The ColdFire boots from the patched
    /// bytes with its DSP initialized before ColdFire startup. The ready pair
    /// is cached under `<snapshot root>/<MAIN>-<key>/`.
    #[cfg(feature = "sharc")]
    #[allow(clippy::too_many_arguments)]
    // split: phase 3
    pub(super) fn load_patched_coupled(
        &mut self,
        bytes: &[u8],
        card: &Option<PathBuf>,
        new: &Analysis,
        base_sha: &str,
        base_bytes: &Option<Vec<u8>>,
        report: &mut Value,
        start: &str,
        initial_buttons: Option<&[(u8, bool)]>,
        reply: &RpcReply,
    ) -> Result<CoupledLoad, RpcError> {
        let rejected = |m: String| RpcError::new(code::FIRMWARE_REJECTED, m);
        let Some(mut audio) = self
            .audio_for_base(base_sha)
            .or_else(|| self.engine.audio().cloned())
        else {
            return Ok(CoupledLoad::Unavailable("no coupled audio inputs".into()));
        };
        let unavailable = |why: String| Ok(CoupledLoad::Unavailable(why));
        let image = match std::fs::canonicalize(&audio.image) {
            Ok(image) => image,
            Err(e) => return unavailable(format!("DSP image {}: {e}", audio.image.display())),
        };
        let dir = image.parent().unwrap_or(Path::new(".")).to_path_buf();
        let cold_idle = dir.join("cold-idle.dsp");
        // The ready inputs must be the base's: SOURCE.json names their .syx.
        if let Some(source) = std::fs::read_to_string(dir.join("SOURCE.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v["syx_sha256"].as_str().map(str::to_string))
            && source != base_sha
        {
            return unavailable(format!(
                "the ready inputs in {} belong to another firmware ({})",
                dir.display(),
                &source[..12.min(source.len())]
            ));
        }
        let main_sha = new
            .main_sha256()
            .ok_or_else(|| rejected("the firmware has no MAIN section".into()))?;
        // A changed DSP starts from raw reset state with the diff applied once,
        // reaches idle, then attaches to the ColdFire. Unchanged DSP restores idle.
        let mut boot_patch = None;
        if let (Some(base), Some(new_dsp)) = (
            base_bytes
                .as_ref()
                .and_then(|b| Analysis::of(b).ok())
                .and_then(|a| a.dsp),
            new.dsp.as_ref(),
        ) && base != *new_dsp
        {
            boot_patch = Some(firmware::dsp_diff(&base, new_dsp).map_err(&rejected)?.patch);
        }
        let cold_state = boot_patch.as_ref().map(|_| dir.join("cold.state"));
        let startup_state = cold_state.as_deref().unwrap_or(&cold_idle);
        if !startup_state.is_file() {
            if cold_state.is_none() {
                return unavailable(format!(
                    "{} not found (run `mise run emu:ready -- <device>`)",
                    cold_idle.display()
                ));
            }
            return Err(rejected(format!(
                "{} not found; regenerate ready inputs with `mise run emu:ready -- <device> --force`",
                startup_state.display()
            )));
        }
        let reset_out = Arc::new(Mutex::new(None));
        let mut extra_key = Vec::new();
        // the pair holds the DSP engine's state, which only the core that wrote it can continue: a regenerated core misses
        extra_key.extend_from_slice(b"core:");
        extra_key.extend_from_slice(sharc_core_identity(base_sha).as_bytes());
        // DIGI_COLD_RELAX_FS=1: a cold boot on a card an earlier run used (a saved project) never runs the DT2 filesystem check
        // the readiness contract waits for: ready at the main panel, as after a soft reset
        let relax_fs = std::env::var_os("DIGI_COLD_RELAX_FS").is_some();
        if relax_fs {
            extra_key.extend_from_slice(b"relax-fs:");
        }
        if let (Some(_), Some(dsp)) = (&boot_patch, new.dsp.as_deref()) {
            use sha2::{Digest, Sha256};
            extra_key.extend_from_slice(b"dsp-raw-init-v1:");
            extra_key.extend_from_slice(&Sha256::digest(dsp));
        }
        // what a later load of the same firmware repeats (a fresh load has no guest reset behind it)
        let stable_extra = extra_key.clone();
        let reset_overlay = self.reset_overlay.take();
        if let Some(o) = &reset_overlay {
            extra_key.extend_from_slice(b"soft-reset:");
            extra_key.extend_from_slice(&overlay_digest(o));
        }
        // the RAM the model keeps across a soft reset (the guest's crash record): written before the first instruction, so the boot and its
        // cached ready pair depend on it
        let reset_ram = self
            .engine
            .reset_ram
            .take()
            .filter(|r| r.iter().any(|b| *b != 0));
        let keep_out = Arc::new(Mutex::new(None));
        let keep_range = plusdrive_format::device_profile::Registry::load()
            .ok()
            .and_then(|reg| {
                reg.identify(base_sha)
                    .ok()
                    .and_then(|(device, _)| device.keep_ram)
            });
        let keep_ram = match (keep_range, &reset_ram) {
            (Some((base, size)), r) => {
                if let Some(r) = r {
                    use sha2::{Digest, Sha256};
                    extra_key.extend_from_slice(b"keep-ram:");
                    extra_key.extend_from_slice(&Sha256::digest(r));
                }
                Some(digi_coupled::cold::KeepRam {
                    base,
                    bytes: size,
                    input: r.clone().unwrap_or_default(),
                    out: keep_out.clone(),
                })
            }
            _ => None,
        };
        // the card's checkpoint, if it names one that this load restores; a cold boot drops the token first (`checkpoint/resume.rs`)
        let core = sharc_core_identity(base_sha);
        let resume = checkpoint::plan_resume(
            &self.snapshot_root(),
            card.as_deref(),
            start,
            report.get("cache_note").is_some(),
            (main_sha, &core),
            || {
                patched_pair_key(
                    main_sha,
                    &image,
                    startup_state,
                    card.as_deref(),
                    &extra_key,
                    self.engine.deliver_exceptions,
                    initial_buttons.unwrap_or_default(),
                )
            },
        )
        .map_err(&rejected)?;
        let pair = self.snapshot_root().join(&resume.stem);
        let (snapshot, dsp_state) = (
            pair.join("digi-audio-m5.snap"),
            pair.join("digi-audio-m5.snap.dsp"),
        );
        audio.image = image.clone();
        audio.snapshot = snapshot.clone();
        audio.state = dsp_state;
        audio.dsp_patch = None;
        audio.automatic = false;
        audio.expected_syx = None;
        let mut install = PatchInstall {
            initial_buttons: initial_buttons.map(<[_]>::to_vec),
            bytes: bytes.to_vec(),
            card: card.clone(),
            new: new.clone(),
            base_sha: base_sha.to_string(),
            base_bytes: base_bytes.clone(),
            audio,
            report: report.clone(),
            dsp_in_boot: boot_patch.is_some(),
            pair: Some(PairInputs {
                main_sha: main_sha.to_string(),
                image: image.clone(),
                cold_state: startup_state.to_path_buf(),
                stable_extra,
                deliver_exceptions: self.engine.deliver_exceptions,
                initial_buttons: initial_buttons.unwrap_or_default().to_vec(),
            }),
        };
        let cache_hit = resume.hit;
        install.report["resume"] = resume.report;
        if cache_hit {
            SnapshotStore::used(&pair);
            install.report["start_used"] = "snapshot-cache".into();
            install.report["cache_hit"] = true.into();
            install.report["snapshot_ok"] = true.into();
            install.report["cache_dir"] = pair.display().to_string().into();
            match self.install_patched_audio(install) {
                Ok(done) => {
                    *report = done;
                    return Ok(CoupledLoad::Done);
                }
                Err(e) if start != "snapshot" => {
                    // A bad cache: drop it and boot cold.
                    report["cache_note"] = format!("cached pair unusable: {}", e.message).into();
                    discard_pair(&pair);
                    return self.load_patched_coupled(
                        bytes,
                        card,
                        new,
                        base_sha,
                        base_bytes,
                        report,
                        "cold",
                        initial_buttons,
                        reply,
                    );
                }
                Err(e) => return Err(e),
            }
        }
        if start == "snapshot" {
            return Err(rejected(format!(
                "no cached pair for this MAIN ({}); start snapshot never boots cold",
                pair.display()
            )));
        }
        // A cold start publishes through staging; an existing pair stays (first writer wins).
        install.report["start_used"] = "cold".into();
        install.report["cache_dir"] = pair.display().to_string().into();
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU64::new(0));
        let worker_progress = progress.clone();
        let fraction = Arc::new(AtomicU64::new(0f64.to_bits()));
        let worker_fraction = fraction.clone();
        let phase = Arc::new(AtomicU8::new(PHASE_STARTING));
        let worker_phase = phase.clone();
        let (done_tx, done) = mpsc::channel();
        let (worker_cancel, worker_bytes, worker_card, worker_base) = (
            cancel.clone(),
            bytes.to_vec(),
            card.clone(),
            base_sha.to_string(),
        );
        // The cold boot writes into a staging dir; one rename publishes the pair (see `publish_pair`).
        let pair_stem = pair
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let pair_tmp = self.snapshot_root().join(pair_staging_name(&pair_stem));
        let (worker_pair, worker_tmp) = (pair.clone(), pair_tmp);
        // A boot that applies this card's overlay or kept RAM, or is asked cold, is not another process's boot to wait for: it
        // claims no lock and never restores a pair. (A patched DSP's `cold_state` is only an input of the key, not a force.)
        let forced_fresh = start == "cold"
            || reset_overlay.is_some()
            || keep_ram.as_ref().is_some_and(|k| !k.input.is_empty());
        let synced = self.card_synced(card.as_deref());
        let mut inputs = digi_coupled::cold::ColdInputs {
            initial_buttons: initial_buttons.unwrap_or_default().to_vec(),
            deliver_exceptions: self.engine.deliver_exceptions,
            image,
            cold_idle,
            cold_state,
            dsp_patch: boot_patch,
            relax_fs_check: reset_overlay.is_some() || relax_fs,
            reset_out: Some(reset_out.clone()),
            keep_ram,
        };
        thread::Builder::new()
            .name("digi-patched-boot".into())
            .spawn(move || {
                // One process boots an entry at a time: another waits for it and restores it (`snapshot_store/boot_lock.rs`).
                let claim = claim_boot_for(
                    forced_fresh,
                    &worker_pair,
                    BootWait::from_env(),
                    || worker_pair.join("digi-audio-m5.snap").is_file(),
                    &worker_cancel,
                );
                let (_boot_lock, restored_after) = match claim {
                    BootClaim::Boot(lock) => (Some(lock), None),
                    BootClaim::Ready { waited } => (None, Some(waited.as_secs_f64())),
                    BootClaim::Unlocked { waited } => {
                        if !waited.is_zero() {
                            eprintln!(
                                "snapshot: waited {:.1} s for another process's boot of {}; booting anyway",
                                waited.as_secs_f64(),
                                worker_pair.display()
                            );
                        }
                        (None, None)
                    }
                };
                if let Some(waited) = restored_after {
                    eprintln!(
                        "snapshot: waited {waited:.1} s for another process's boot of {}",
                        worker_pair.display()
                    );
                    let _ = done_tx.send(Ok(PatchBooted {
                        icount: 0,
                        frames: 0,
                        wall_seconds: 0.0,
                        dsp_start_seconds: 0.0,
                        waited_seconds: Some(waited),
                    }));
                    return;
                }
                let result = card_for(worker_card).and_then(|(mut card_obj, _)| {
                    // A card with saved writes was used before: the firmware skips its filesystem check (see `saved_overlay_applied`).
                    inputs.relax_fs_check |= saved_overlay_applied(card_obj.as_ref(), synced);
                    if let Some(sectors) = &reset_overlay {
                        // A guest with no card file still writes to the default blank card: lay its writes over a new one,
                        // or a soft reset loses them (an upload then a RESTART booted on an empty store).
                        let card = card_obj.get_or_insert_with(Card::default);
                        apply_overlay_sectors(card, sectors)?;
                    }
                    let booted = digi_coupled::cold::boot_patched_to_ready(
                        &worker_bytes,
                        card_obj,
                        &worker_base,
                        &inputs,
                        &worker_tmp,
                        &worker_cancel,
                        |p| {
                            worker_progress.store(p.icount, Ordering::Relaxed);
                            worker_fraction.store(p.fraction.to_bits(), Ordering::Relaxed);
                            let phase = match p.phase {
                                digi_coupled::cold::ColdPhase::Dsp => PHASE_DSP,
                                digi_coupled::cold::ColdPhase::ColdFire => PHASE_COLDFIRE,
                            };
                            worker_phase.store(phase, Ordering::Relaxed);
                        },
                    );
                    match booted {
                        // The boot's own result is reported even when another boot published the same pair first.
                        Ok(report) => publish_pair(&worker_tmp, &worker_pair)
                            .map(|_| {
                                if let Some(root) = worker_pair.parent() {
                                    SnapshotStore::from_env(root).evict_except(&worker_pair);
                                }
                                report
                            })
                            .map_err(|e| format!("publish {}: {e}", worker_pair.display())),
                        Err(e) => {
                            let _ = std::fs::remove_dir_all(&worker_tmp);
                            Err(e)
                        }
                    }
                });
                let _ = done_tx.send(result.map(|r| PatchBooted {
                    icount: r.icount,
                    frames: r.frames,
                    wall_seconds: r.wall_seconds,
                    dsp_start_seconds: r.dsp_start_seconds,
                    waited_seconds: None,
                }));
            })
            .map_err(|e| RpcError::io(format!("boot thread: {e}")))?;
        self.patch_job = Some(PatchJob {
            done,
            cancel,
            reply: reply.clone(),
            started: Instant::now(),
            progress,
            fraction,
            phase,
            install,
            flash_boot: None,
            reset_out,
            keep_out,
        });
        Ok(CoupledLoad::Started)
    }

    #[cfg(not(feature = "sharc"))]
    #[allow(clippy::too_many_arguments)]
    // split: phase 3
    pub(super) fn load_patched_coupled(
        &mut self,
        _bytes: &[u8],
        _card: &Option<PathBuf>,
        _new: &Analysis,
        _base_sha: &str,
        _base_bytes: &Option<Vec<u8>>,
        _report: &mut Value,
        _start: &str,
        _initial_buttons: Option<&[(u8, bool)]>,
        _reply: &RpcReply,
    ) -> Result<CoupledLoad, RpcError> {
        Ok(CoupledLoad::Unavailable(
            "this build has no coupled audio".into(),
        ))
    }
}
