//! Loading a patched image: the pair it restores or builds, and when the boot cache applies.

use super::*;

/// Whether the ready-state snapshot cache of a patched MAIN applies: not to a device whose second CPU will run (the DSP choice
/// is on and the runtime has a peer CPU), because a snapshot does not carry that CPU.
fn boot_cache_applies(dsp: bool, has_peer_cpu: bool) -> bool {
    !(dsp && has_peer_cpu)
}

impl Controller {
    /// A MAIN the profile does not know: boot the patched build of
    /// `base_sha` (ColdFire only), from the snapshot cache when there is one
    /// and otherwise cold, saving the cache once it is ready.
    #[allow(clippy::too_many_arguments)]
    // split: phase 2
    pub(super) fn load_patched(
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
        if self.reset_overlay.is_none() && self.engine.reset_ram.is_none() {
            self.engine.boot_resets = 0;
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
        let resetting = self.reset_overlay.is_some() || self.engine.reset_ram.is_some();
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
            .map_or(self.engine.pacing.playback(), |audio| audio.playback);
        let mut runtime =
            Runtime::new_patched(&bytes, card_obj, &base_sha, playback).map_err(&rejected)?;
        if zero {
            runtime.enable_zero_dsp_timing().map_err(&rejected)?;
        }
        if resetting || used_card || std::env::var_os("DIGI_COLD_RELAX_FS").is_some() {
            // A used card may skip the boot-time filesystem check, as on the coupled reset path.
            runtime.relax_fs_check();
        }
        if let Some(ram) = &self.engine.reset_ram {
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
        let cache = cache.filter(|_| boot_cache_applies(self.engine.dsp, runtime.has_peer_cpu()));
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
        self.engine.loaded = Some(Loaded {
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
        self.engine.reset_ram = None;
        self.out.set_session(self.out.session().max(1));
        self.emit(EngineEvent::SessionChanged {
            reason: "firmware.load",
        });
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

#[cfg(all(test, feature = "sharc"))]
mod tests;
