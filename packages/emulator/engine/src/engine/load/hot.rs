//! A load with the same MAIN: no restart, the DSP words that changed are injected.

use super::*;

impl Engine {
    /// MAIN is the same: no restart; hot-inject the DSP words that changed.
    pub fn load_hot(
        &mut self,
        bytes: Vec<u8>,
        new: Analysis,
        running: Analysis,
        report: &mut Value,
    ) -> EngineResult<()> {
        let dsp_changed = running
            .changed_sections(&new)
            .iter()
            .any(|id| Some(*id) == new.roles.dsp);
        report["start_used"] = "none".into();
        if dsp_changed {
            let has_audio = self.runtime.as_ref().is_some_and(Runtime::has_audio);
            report["audio"] = has_audio.into();
            match (has_audio, &running.dsp, &new.dsp) {
                (true, Some(old), Some(new_dsp)) => {
                    let diff = firmware::dsp_diff(old, new_dsp).map_err(EngineError::rejected)?;
                    report["dsp"] = self.inject_diff(diff)?;
                    report["start_used"] = "hot-dsp".into();
                }
                (false, ..) => {
                    report["dsp"] = json!({"applied": false, "reason": "no DSP audio session"});
                }
                _ => {
                    return Err(EngineError::rejected(
                        "the firmware has no DSP section to diff",
                    ));
                }
            }
        } else {
            report["audio"] = self.runtime.as_ref().is_some_and(Runtime::has_audio).into();
        }
        if let Some(loaded) = self.loaded.as_mut() {
            if loaded.current[..] != bytes[..] {
                self.flash_boot = None;
            }
            loaded.runtime_info = installed_runtime_info(&bytes, report);
            loaded.current = HashedImage::new(bytes);
            loaded.current_analysis = Some(new);
        }
        Ok(())
    }

    /// Inject the DSP words of `diff` into the running DSP session; what was applied.
    pub(in crate::engine) fn inject_diff(
        &mut self,
        diff: firmware::DspDiff,
    ) -> EngineResult<Value> {
        let (changed, dropped, ranges) = (diff.changed_bytes, diff.dropped_bytes, diff.ranges);
        let injected = if diff.patch.ops.is_empty() {
            json!({"ops": 0})
        } else {
            self.runtime
                .as_mut()
                .ok_or_else(EngineError::no_firmware)?
                .inject_dsp_patch(diff.patch)
                .map_err(|e| EngineError::new(ErrorKind::AudioUnavailable, e))?
        };
        Ok(json!({
            "applied": true, "changed_bytes": changed, "ranges": ranges,
            "dropped_bytes": dropped, "injected": injected,
        }))
    }

    /// A DSP patch file on top of the image that was just loaded: the words it writes; the report gets what was injected.
    pub fn inject_patch_file(
        &mut self,
        patch: sharc_peer::dsp_patch::DspPatch,
        report: &mut Value,
    ) -> EngineResult<()> {
        let ops = patch.ops.len();
        let injected = self
            .runtime
            .as_mut()
            .ok_or_else(EngineError::no_firmware)?
            .inject_dsp_patch(patch)
            .map_err(|e| EngineError::new(ErrorKind::AudioUnavailable, e))?;
        report["dsp_patch_file"] = json!({"ops": ops, "injected": injected});
        if report["start_used"] == "none" {
            report["start_used"] = "hot-dsp".into();
        }
        Ok(())
    }
}
