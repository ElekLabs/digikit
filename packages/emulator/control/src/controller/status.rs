//! The status and runtime-introspection requests: `status`, the watchdog, CPU exceptions and the runtime maps.

use super::*;

/// One poll of the CPU meters (`status.load`): null until the first window has closed.
pub(super) fn poll_load(
    meter: &mut load::Meter,
    status: &elektron_native_boot::Status,
    audio: &Value,
) -> Value {
    let Some(factors) = load::Factors::for_device(&status.device) else {
        return Value::Null;
    };
    let tiers = &audio["dsp_tiers"];
    let counters = load::Counters {
        cf_busy: status.interpreted_instructions,
        cf_total: status.interpreted_instructions
            + status.idle_fast_forwarded_instructions
            + status.ram_clear_fast_forwarded_instructions,
        dsp: tiers["audio_s"].as_f64().map(|audio_s| load::DspCounters {
            audio_s,
            instructions: tiers["instructions"].as_u64().unwrap_or(0),
            idle_skip: tiers["idle_skip"].as_u64().unwrap_or(0),
        }),
    };
    meter
        .poll(&factors, counters)
        .map_or(Value::Null, |l| l.to_json())
}

/// The few audio fields a status poll wants (never syncs the DSP).
fn summarize_audio(runtime: &mut Runtime) -> Value {
    let Some(report) = runtime.audio_status() else {
        return Value::Null;
    };
    json!({
        "frames": report["frames"], "missing_blocks": report["missing_blocks"],
        "halted": report["halted"], "sink_connected": report["sink_connected"],
        "source_audio_seconds": report["source_audio_seconds"],
        "dsp_tiers": report["dsp_tiers"], "dsp_core": report["dsp_core"],
        "continuity": report["continuity"],
    })
}

impl Controller {
    pub(super) fn rpc_status(&mut self) -> RpcResult {
        let loaded = self.engine.loaded.as_ref().map(|l| {
            json!({
                "base_sha256": l.base_sha,
                "syx_sha256": firmware::sha256_hex(&l.current),
                "card": l.card,
                "injected": l.base.as_ref() != Some(&l.current),
                "runtime": l.runtime_info,
            })
        });
        // One job: a cold boot, else a card load, else a stepping job.
        let job = if let Some(j) = &self.patch_job {
            // The count restarts at 0 when a soft reset reboots the job, so a client counts any change as progress.
            let (phase, progress) = match j.phase.load(Ordering::Relaxed) {
                // The phase is only reported with a DSP start; a load without the DSP just boots.
                PHASE_DSP if self.engine.dsp => ("starting the DSP", Value::Null),
                PHASE_DSP => ("booting", Value::Null),
                PHASE_COLDFIRE => (
                    "booting",
                    json!(f64::from_bits(j.fraction.load(Ordering::Relaxed))),
                ),
                _ => ("booting", Value::Null),
            };
            Some(json!({
                "kind": "boot", "phase": phase,
                "icount": j.progress.load(Ordering::Relaxed),
                "progress": progress,
                "wall_seconds": j.started.elapsed().as_secs_f64(),
            }))
        } else if let Some(j) = &self.card_job {
            let status = j.status.lock().map(|s| s.clone()).unwrap_or(Value::Null);
            Some(json!({
                "kind": "card", "phase": status["phase"], "progress": status["fraction"],
                "wall_seconds": j.started.elapsed().as_secs_f64(),
            }))
        } else {
            self.engine.job.as_ref().map(
                |j| json!({"kind": j.label, "wall_seconds": j.started.elapsed().as_secs_f64()}),
            )
        };
        let scheduled = self.engine.schedule.len();
        let Some(runtime) = self.engine.runtime.as_mut() else {
            return Ok(json!({"firmware": null, "job": job, "flash_boot": null}));
        };
        let status = runtime.status();
        let cf = serde_json::to_value(&status).unwrap_or(Value::Null);
        let audio = summarize_audio(runtime);
        let load = poll_load(&mut self.load_meter, &status, &audio);
        let dsp = runtime.companion_kind().as_str();
        let frame = runtime.current_frame().map(|(revision, _)| revision);
        Ok(json!({
            "controller_cpu_ns": elektron_native_boot::thread_cpu_ns(),
            "firmware": loaded, "cf": cf, "audio": audio, "dsp": dsp, "dsp_enabled": self.engine.dsp, "dsp_flag": self.dsp_flag, "job": job,
            "scheduled_inputs": scheduled, "frame_revision": frame, "flash_boot": self.engine.flash_boot.as_ref().map(FlashBoot::receipt),
            "heartbeat": {"mainloop_hits": cf["mainloop_hits"], "stalled": self.health.stalled(),
                          "stall_count": self.health.stall_count, "stall_ms": self.health.stall_ms,
                          "underrun_count": self.health.underrun_count,
                          "mainloop_pc": cf["mainloop_pc"]},
            "dsp_frames": frames(runtime),
            "load": load,
        }))
    }

    /// `watchdog.config {stall_ms}`: set the stall threshold in emulated ms (0 disables) and
    /// report the heartbeat.
    pub(super) fn rpc_watchdog(&mut self, p: &Params) -> RpcResult {
        if let Ok(ms) = p.u64("stall_ms") {
            self.health.stall_ms = ms;
        }
        let hits = self
            .engine
            .runtime
            .as_mut()
            .map(|r| r.status().mainloop_hits);
        Ok(
            json!({"stall_ms": self.health.stall_ms, "stalled": self.health.stalled(),
                  "stall_count": self.health.stall_count,
                  "mainloop_hits": hits}),
        )
    }

    /// `cpu.exceptions {deliver}`: a CPU exception runs the guest's handler (`true`) or stops the run with an error (`false`, the default). Kept
    /// for every runtime installed later (a soft reset boots a new one). The digikit runtime's crash capture needs it
    /// (docs/findings/46-digikit-debug.md).
    pub(super) fn rpc_cpu_exceptions(&mut self, p: &Params) -> RpcResult {
        if let Some(deliver) = p.opt_bool("deliver")? {
            self.engine.deliver_exceptions = deliver;
            if let Some(r) = self.engine.runtime.as_mut() {
                r.set_deliver_exceptions(deliver);
            }
        }
        Ok(json!({"deliver": self.engine.deliver_exceptions}))
    }

    /// `runtime.maps {modules_dir?}`: what a host needs to name addresses of the image that runs now: `{image_sha256, matches, ship, symbols}`.
    /// `ship` is the ship map (docs/ADDRMAP.md) as JSON text; `symbols` maps `DKRT_STATE`, `DKRT_HOST_DIR` and `dyndsp_info` to their byte
    /// addresses, the memory the host reads (`mem.cf.peek`) for the load table. The map is made from the running image's patch record, so
    /// after a `dev.reload` swap the next call answers for the new image. `matches` is false when the image on disk gives other bytes than
    /// the running ones (a hot DSP injection, or an object changed since): the names may be wrong. An image with no patch record is an error.
    pub(super) fn rpc_runtime_maps(&mut self, p: &Params) -> RpcResult {
        let rejected =
            |m: String| RpcError::new(code::FIRMWARE_REJECTED, format!("runtime.maps: {m}"));
        let loaded = self
            .engine
            .loaded
            .as_ref()
            .ok_or_else(RpcError::no_firmware)?;
        let sha = firmware::sha256_hex(&loaded.current);
        if let Some((s, v)) = &self.engine.maps_cache
            && *s == sha
        {
            return Ok(v.clone());
        }
        let record = patchkit::verify::patch_record(&loaded.current)
            .map_err(|e| rejected(e.to_string()))?
            .ok_or_else(|| rejected("the running image has no patch record (load a patched image or `runtime: true`)".into()))?;
        let root = runtime_patch::find_root(
            p.opt_str("modules_dir")?
                .map(Path::new)
                .or(self.engine.paths().repo_root.as_deref()),
        )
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
        self.engine.maps_cache = Some((sha, value.clone()));
        Ok(value)
    }
}
