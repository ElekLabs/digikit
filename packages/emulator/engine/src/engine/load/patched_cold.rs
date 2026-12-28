//! Loading a patched image on ColdFire only: the ready state it restores or the boot it starts.

use super::*;

/// Whether the ready-state snapshot cache of a patched MAIN applies: not to a device whose second CPU will run (the DSP choice
/// is on and the runtime has a peer CPU), because a snapshot does not carry that CPU.
fn boot_cache_applies(dsp: bool, has_peer_cpu: bool) -> bool {
    !(dsp && has_peer_cpu)
}

/// A patched MAIN the profile has no coupled inputs for.
pub struct ColdFireLoad<'a> {
    pub bytes: Vec<u8>,
    pub card: Option<PathBuf>,
    pub new: Analysis,
    pub base_sha: String,
    pub base_bytes: Option<Vec<u8>>,
    pub start: Start,
    /// Panel transitions queued before the first instruction of a cold boot; the cache entry's name holds them.
    pub initial_buttons: &'a [(u8, bool)],
    /// The store's entry for this MAIN and card; a soft reset's private card and RAM never use it.
    pub cache: Option<&'a dyn BootCache>,
    /// `DIGI_COLD_RELAX_FS` is set.
    pub relax_env: bool,
    /// The card comes from a synced card folder.
    pub synced: bool,
}

impl Engine {
    /// A patched load begins: it is a new reset sequence unless the guest's own reset leads to it.
    pub fn begin_patched_load(&mut self) {
        if self.reset_overlay.is_none() && self.reset_ram.is_none() {
            self.boot_resets = 0;
        }
    }

    /// A MAIN the profile does not know: boot the patched build of `base_sha` (ColdFire only), from the snapshot cache when there is
    /// one and otherwise cold, saving the cache once it is ready. The ticket of the boot job when one started.
    pub fn load_patched_cold(
        &mut self,
        load: ColdFireLoad,
        report: &mut Value,
    ) -> EngineResult<Option<Ticket>> {
        let ColdFireLoad {
            bytes,
            card,
            new,
            base_sha,
            base_bytes,
            start,
            initial_buttons,
            cache,
            relax_env,
            synced,
        } = load;
        let options = self.load_options();
        let dsp = options.dsp_mode();
        // A soft reset's private card/RAM state must neither restore nor replace the
        // initial-load cache for this MAIN. Keep it until installation succeeds.
        let resetting = self.reset_overlay.is_some() || self.reset_ram.is_some();
        let cache = if resetting { None } else { cache };
        let (mut card_obj, error) = crate::card_for(card.clone()).map_err(EngineError::rejected)?;
        if let Some(sectors) = &self.reset_overlay {
            apply_overlay_sectors(card_obj.get_or_insert_with(Default::default), sectors)
                .map_err(EngineError::rejected)?;
        }
        let used_card = saved_overlay_applied(card_obj.as_ref(), synced);
        let playback = options.patched_playback();
        let mut runtime = Runtime::new_patched(&bytes, card_obj, &base_sha, playback)
            .map_err(EngineError::rejected)?;
        // a peer-CPU device's stand-in needs nothing of the image; the other devices' link responder needs its windows
        let link_image = if runtime.has_peer_cpu() {
            None
        } else {
            self.link_window_rows(dsp, &bytes, base_bytes.as_deref(), &base_sha)?
        };
        if dsp.without_engine() {
            self.enable_dsp_stand_in(&mut runtime, dsp, link_image)
                .map_err(EngineError::rejected)?;
        }
        if resetting || used_card || relax_env {
            // A used card may skip the boot-time filesystem check, as on the coupled reset path.
            runtime.relax_fs_check();
        }
        // the reset status register shows which reset began this boot: a guest reset (RCM.RCR) or a power-on
        runtime.set_reset_status(resetting);
        if let Some(ram) = &self.reset_ram {
            let registry = plusdrive_format::device_profile::Registry::load()
                .map_err(|e| EngineError::rejected(e.to_string()))?;
            let (device, _) = registry
                .identify(&base_sha)
                .map_err(|e| EngineError::rejected(e.to_string()))?;
            let (base, size) = device
                .keep_ram
                .ok_or_else(|| EngineError::rejected("soft reset RAM has no device keep range"))?;
            if ram.len() != size as usize || ram.len() % 4 != 0 {
                return Err(EngineError::rejected(
                    "soft reset RAM does not match the device keep range",
                ));
            }
            runtime.poke_ram(base, ram).map_err(EngineError::rejected)?;
        }
        // A ready snapshot holds no running peer CPU, and its key (MAIN, card) does not name the peer mode: one saved in
        // the responder mode, or by an earlier build, would restore a MAIN that already handed its peer program over, and the
        // peer would never start (0.00x for ever). A running peer boots cold; the responder (DSP off) keeps the cache.
        let cache = cache.filter(|_| boot_cache_applies(options.dsp(), runtime.has_peer_cpu()));
        let cache_hit = start != Start::Cold && cache.is_some_and(|c| c.exists());
        if cache_hit && let Some(cache) = cache {
            cache.used();
        }
        if let Some(cache) = cache {
            report["cache_dir"] = cache.path().display().to_string().into();
        }
        report["audio"] = false.into();
        report["dsp"] = json!({
            "applied": false,
            "reason": "a patched MAIN boots the ColdFire side only; DSP state cannot be rebuilt",
        });
        let mut boot_job = false;
        if cache_hit {
            match cache
                .expect("cache hit")
                .read()
                .map_err(|e| e.to_string())
                .and_then(|data| runtime.restore_state(&data))
            {
                Ok(()) => {
                    report["start_used"] = "snapshot-cache".into();
                    report["cache_hit"] = true.into();
                    report["snapshot_ok"] = true.into();
                }
                Err(e) => {
                    if start == Start::Snapshot {
                        return Err(EngineError::rejected(format!(
                            "cached snapshot unusable: {e}"
                        )));
                    }
                    // A fresh emulator for the cold start: a failed restore
                    // may have changed the state.
                    let (card_obj, new_error) =
                        crate::card_for(card.clone()).map_err(EngineError::rejected)?;
                    runtime = Runtime::new_patched(&bytes, card_obj, &base_sha, playback)
                        .map_err(EngineError::rejected)?;
                    if dsp.without_engine() {
                        self.enable_dsp_stand_in(&mut runtime, dsp, link_image)
                            .map_err(EngineError::rejected)?;
                    }
                    report["cache_note"] = format!("cached snapshot unusable: {e}").into();
                    boot_job = true;
                    let _ = new_error;
                }
            }
        } else if start == Start::Snapshot {
            return Err(EngineError::rejected(format!(
                "no cached snapshot for this MAIN ({}); start snapshot never boots cold",
                cache.map_or_else(|| "soft reset".into(), |c| c.path().display().to_string())
            )));
        } else {
            boot_job = true;
        }
        if boot_job {
            report["start_used"] = "cold".into();
            for &(code, down) in initial_buttons {
                runtime
                    .button(code, down)
                    .map_err(EngineError::bad_params)?;
            }
        }
        self.loaded = Some(Loaded {
            base: base_bytes,
            base_sha,
            runtime_info: installed_runtime_info(&bytes, report),
            current: HashedImage::new(bytes),
            card: card.clone(),
            base_analysis: None,
            current_analysis: Some(new),
            pair: None,
        });
        self.install(runtime, error);
        self.note_install(InstalledAs::PatchedCold, card);
        self.reset_overlay = None;
        self.reset_ram = None;
        self.emit(EngineEvent::SessionStarted {
            reason: "firmware.load",
        });
        if boot_job {
            let partial = report.clone();
            let kind = JobKind::Boot {
                cache: cache.map(|c| c.path().to_path_buf()),
                limit: BOOT_LIMIT,
                initial_buttons: initial_buttons.to_vec(),
            };
            return Ok(Some(self.start_job(kind, None, partial, "firmware.load")));
        }
        Ok(None)
    }
}

#[cfg(all(test, feature = "sharc"))]
mod tests;
