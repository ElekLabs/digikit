//! What the runtime reports about itself for a status poll, and the maps of the running image.

use std::path::Path;

use elektron_native_boot::Status;

use super::*;
use crate::{firmware, runtime_patch};

/// The runtime's figures for `status`.
pub(crate) struct RuntimeStatus {
    pub(crate) status: Status,
    /// The few audio fields a poll wants (never syncs the DSP).
    pub(crate) audio: Value,
    pub(crate) dsp: &'static str,
    pub(crate) frame_revision: Option<u64>,
    pub(crate) dsp_frames: u64,
}

impl Engine {
    /// The loaded firmware as `status` shows it.
    pub(crate) fn loaded_summary(&self) -> Option<Value> {
        self.loaded.as_ref().map(|l| {
            json!({
                "base_sha256": l.base_sha,
                "syx_sha256": firmware::sha256_hex(&l.current),
                "card": l.card,
                "injected": l.base.as_ref() != Some(&l.current),
                "runtime": l.runtime_info,
            })
        })
    }

    /// The running job as `status` shows it (a stepping job; boots and card loads are the plumbing's).
    pub(crate) fn job_summary(&self) -> Option<Value> {
        self.job
            .as_ref()
            .map(|j| json!({"kind": j.label, "wall_seconds": j.started.elapsed().as_secs_f64()}))
    }

    /// Inputs scheduled and not yet delivered.
    pub(crate) fn scheduled_count(&self) -> usize {
        self.schedule.len()
    }

    /// The DSP choice in force.
    pub(crate) fn dsp_enabled(&self) -> bool {
        self.dsp
    }

    /// Whether CPU exceptions run the guest's handler.
    pub(crate) fn deliver_exceptions(&self) -> bool {
        self.deliver_exceptions
    }

    /// The receipt of the guest flash that installed the current image, or null.
    pub(crate) fn flash_receipt(&self) -> Value {
        self.flash_boot.as_ref().map(FlashBoot::receipt).into()
    }

    /// Whether the runtime's second core is a SHARC DSP.
    pub(crate) fn dsp_active(&self) -> bool {
        self.runtime
            .as_ref()
            .is_some_and(|r| r.companion_kind().as_str() == "sharc")
    }

    /// The runtime's status for a poll, or `None` without a runtime.
    pub(crate) fn runtime_status(&mut self) -> Option<RuntimeStatus> {
        let runtime = self.runtime.as_mut()?;
        let status = runtime.status();
        let audio = match runtime.audio_status() {
            None => Value::Null,
            Some(report) => json!({
                "frames": report["frames"], "missing_blocks": report["missing_blocks"],
                "halted": report["halted"], "sink_connected": report["sink_connected"],
                "source_audio_seconds": report["source_audio_seconds"],
                "dsp_tiers": report["dsp_tiers"], "dsp_core": report["dsp_core"],
                "continuity": report["continuity"],
            }),
        };
        Some(RuntimeStatus {
            status,
            audio,
            dsp: runtime.companion_kind().as_str(),
            frame_revision: runtime.current_frame().map(|(revision, _)| revision),
            dsp_frames: frames(runtime),
        })
    }

    /// The main loop's heartbeat count, or `None` without a runtime.
    pub(crate) fn mainloop_hits(&mut self) -> Option<u64> {
        self.runtime.as_mut().map(|r| r.status().mainloop_hits)
    }

    /// What a host needs to name addresses of the image that runs now: `{image_sha256, matches, ship, symbols}`, made from the running
    /// image's patch record and kept for the image with this SHA-256. `modules_dir` replaces the repository root.
    pub(crate) fn runtime_maps(&mut self, modules_dir: Option<&Path>) -> EngineResult<Value> {
        let rejected =
            |m: String| EngineError::new(ErrorKind::FirmwareRejected, format!("runtime.maps: {m}"));
        let loaded = self.loaded.as_ref().ok_or_else(EngineError::no_firmware)?;
        let sha = firmware::sha256_hex(&loaded.current);
        if let Some((s, v)) = &self.maps_cache
            && *s == sha
        {
            return Ok(v.clone());
        }
        let record = patchkit::verify::patch_record(&loaded.current)
            .map_err(|e| rejected(e.to_string()))?
            .ok_or_else(|| rejected("the running image has no patch record (load a patched image or `runtime: true`)".into()))?;
        let root = runtime_patch::find_root(modules_dir.or(self.paths.repo_root.as_deref()))
            .map_err(&rejected)?;
        let stock = loaded
            .base
            .clone()
            .filter(|b| firmware::sha256_hex(b) == record.base_sha256)
            .or_else(|| runtime_patch::find_stock(&root, &record.base_sha256))
            .ok_or_else(|| {
                rejected(format!(
                    "the stock image {} is not in firmware/",
                    record.base_sha256
                ))
            })?;
        let maps = runtime_patch::image_maps(&root, &stock, &loaded.current).map_err(&rejected)?;
        let value = json!({
            "image_sha256": sha,
            "matches": maps.matches,
            "ship": maps.ship,
            "symbols": maps.symbols,
        });
        self.maps_cache = Some((sha, value.clone()));
        Ok(value)
    }
}
