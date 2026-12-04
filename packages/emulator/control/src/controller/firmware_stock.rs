//! Loading a stock image: cold, over the running one, and hot with a DSP diff.

use super::*;

impl Controller {
    /// First load of a known firmware, as the webview does it.
    // split: phase 2
    pub(super) fn load_stock(
        &mut self,
        bytes: Vec<u8>,
        card: Option<PathBuf>,
        new: Analysis,
        report: &mut Value,
        start: &str,
    ) -> Result<bool, RpcError> {
        // A firmware with a DSP restores a ready snapshot (it holds the DSP state); one
        // without a DSP has none and boots cold. The roles come from the registry, or from the stock
        // base a patch record names, so a patched image answers as its base does.
        if start == "cold" && new.roles.dsp.is_some() {
            return Err(RpcError::bad_params(
                "start cold needs a patched MAIN; a stock firmware restores its snapshot",
            ));
        }
        let (runtime, error) = runtime_from(
            &bytes,
            card.clone(),
            self.audio.as_ref(),
            self.engine.pacing.playback(),
            self.card_synced(card.as_deref()),
        )
        .map_err(|e| RpcError::new(code::FIRMWARE_REJECTED, e))?;
        report["audio"] = runtime.has_audio().into();
        report["snapshot_ok"] = (runtime.has_audio() || runtime.is_zero()).into();
        report["start_used"] = if runtime.has_audio() || runtime.is_zero() {
            "snapshot"
        } else {
            "cold"
        }
        .into();
        self.adopt_card_folder(card.as_ref());
        let mut loaded = Loaded::stock(bytes, card);
        if let Some(set) = report
            .get("runtime")
            .filter(|r| r["patched"] == true && r["set"].is_string())
        {
            loaded.runtime_info = Some(set.clone());
        }
        loaded.base_analysis = Some(new.clone());
        loaded.current_analysis = Some(new);
        self.engine.loaded = Some(loaded);
        self.install(runtime, error);
        self.out.set_session(self.out.session().max(1));
        self.emit(EngineEvent::SessionChanged {
            reason: "firmware.load",
        });
        Ok(false)
    }

    /// The running firmware has the same MAIN as `new` or `new`'s MAIN is the
    /// base's: rebuild from the base (snapshot restore with audio) and
    /// re-apply the DSP difference.
    // split: phase 2
    pub(super) fn load_stock_over(
        &mut self,
        base_bytes: Vec<u8>,
        bytes: Vec<u8>,
        card: Option<PathBuf>,
        new: Analysis,
        base_analysis: Option<Analysis>,
        report: &mut Value,
        start: &str,
    ) -> Result<bool, RpcError> {
        if start == "cold" && new.roles.dsp.is_some() {
            return Err(RpcError::bad_params(
                "start cold is for a patched MAIN; this MAIN is the base's",
            ));
        }
        let (runtime, error) = runtime_from(
            &base_bytes,
            card.clone(),
            self.audio.as_ref(),
            self.engine.pacing.playback(),
            self.card_synced(card.as_deref()),
        )
        .map_err(|e| RpcError::new(code::FIRMWARE_REJECTED, e))?;
        report["audio"] = runtime.has_audio().into();
        report["snapshot_ok"] = (runtime.has_audio() || runtime.is_zero()).into();
        report["start_used"] = if runtime.has_audio() || runtime.is_zero() {
            "snapshot"
        } else {
            "cold"
        }
        .into();
        let base_sha = firmware::sha256_hex(&base_bytes);
        self.adopt_card_folder(card.as_ref());
        self.engine.loaded = Some(Loaded {
            base: Some(base_bytes),
            base_sha,
            runtime_info: installed_runtime_info(&bytes, report),
            current: bytes.clone(),
            card,
            base_analysis: base_analysis.clone(),
            current_analysis: Some(new.clone()),
            pair: None,
        });
        self.install(runtime, error);
        self.emit(EngineEvent::SessionChanged {
            reason: "firmware.load",
        });
        // DSP words that differ from the base.
        if let (Some(base), Some(new_dsp)) = (base_analysis.and_then(|b| b.dsp), new.dsp)
            && base != new_dsp
        {
            let diff = firmware::dsp_diff(&base, &new_dsp)
                .map_err(|e| RpcError::new(code::FIRMWARE_REJECTED, e))?;
            report["dsp"] = self.inject_diff(diff)?;
        }
        Ok(false)
    }

    /// MAIN is the same: no restart; hot-inject the DSP words that changed.
    pub(super) fn load_hot(
        &mut self,
        bytes: Vec<u8>,
        new: Analysis,
        running: Analysis,
        report: &mut Value,
    ) -> Result<bool, RpcError> {
        let dsp_changed = running
            .changed_sections(&new)
            .iter()
            .any(|id| Some(*id) == new.roles.dsp);
        report["start_used"] = "none".into();
        if dsp_changed {
            let has_audio = self.engine.runtime.as_ref().is_some_and(Runtime::has_audio);
            report["audio"] = has_audio.into();
            match (has_audio, &running.dsp, &new.dsp) {
                (true, Some(old), Some(new_dsp)) => {
                    let diff = firmware::dsp_diff(old, new_dsp)
                        .map_err(|e| RpcError::new(code::FIRMWARE_REJECTED, e))?;
                    report["dsp"] = self.inject_diff(diff)?;
                    report["start_used"] = "hot-dsp".into();
                }
                (false, ..) => {
                    report["dsp"] = json!({"applied": false, "reason": "no DSP audio session"});
                }
                _ => {
                    return Err(RpcError::new(
                        code::FIRMWARE_REJECTED,
                        "the firmware has no DSP section to diff",
                    ));
                }
            }
        } else {
            report["audio"] = self
                .engine
                .runtime
                .as_ref()
                .is_some_and(Runtime::has_audio)
                .into();
        }
        if let Some(loaded) = self.engine.loaded.as_mut() {
            if loaded.current != bytes {
                self.engine.flash_boot = None;
            }
            loaded.runtime_info = installed_runtime_info(&bytes, report);
            loaded.current = bytes;
            loaded.current_analysis = Some(new);
        }
        Ok(false)
    }

    pub(super) fn inject_diff(&mut self, diff: firmware::DspDiff) -> Result<Value, RpcError> {
        let (changed, dropped, ranges) = (diff.changed_bytes, diff.dropped_bytes, diff.ranges);
        let injected = if diff.patch.ops.is_empty() {
            json!({"ops": 0})
        } else {
            self.engine
                .runtime
                .as_mut()
                .ok_or_else(RpcError::no_firmware)?
                .inject_dsp_patch(diff.patch)
                .map_err(|e| RpcError::new(code::AUDIO_UNAVAILABLE, e))?
        };
        Ok(json!({
            "applied": true, "changed_bytes": changed, "ranges": ranges,
            "dropped_bytes": dropped, "injected": injected,
        }))
    }
}
