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
        let Some(RuntimeStatus {
            status,
            audio,
            dsp,
            frame_revision: frame,
            dsp_frames,
        }) = self.engine.runtime_status()
        else {
            return Ok(json!({"firmware": null, "job": job, "flash_boot": null}));
        };
        let cf = serde_json::to_value(&status).unwrap_or(Value::Null);
        let load = poll_load(&mut self.load_meter, &status, &audio);
        Ok(json!({
            "controller_cpu_ns": elektron_native_boot::thread_cpu_ns(),
            "firmware": loaded, "cf": cf, "audio": audio, "dsp": dsp, "dsp_enabled": self.engine.dsp, "dsp_flag": self.dsp_flag, "job": job,
            "scheduled_inputs": scheduled, "frame_revision": frame, "flash_boot": self.engine.flash_boot.as_ref().map(FlashBoot::receipt),
            "heartbeat": {"mainloop_hits": cf["mainloop_hits"], "stalled": self.health.stalled(),
                          "stall_count": self.health.stall_count, "stall_ms": self.health.stall_ms,
                          "underrun_count": self.health.underrun_count,
                          "mainloop_pc": cf["mainloop_pc"]},
            "dsp_frames": dsp_frames,
            "load": load,
        }))
    }

    /// `watchdog.config {stall_ms}`: set the stall threshold in emulated ms (0 disables) and
    /// report the heartbeat.
    pub(super) fn rpc_watchdog(&mut self, p: &Params) -> RpcResult {
        if let Ok(ms) = p.u64("stall_ms") {
            self.health.stall_ms = ms;
        }
        let hits = self.engine.mainloop_hits();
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
            self.engine.set_deliver_exceptions(deliver);
        }
        Ok(json!({"deliver": self.engine.deliver_exceptions}))
    }

    /// `runtime.maps {modules_dir?}`: what a host needs to name addresses of the image that runs now (see `Engine::runtime_maps`):
    /// `{image_sha256, matches, ship, symbols}`. `ship` is the ship map (docs/ADDRMAP.md) as JSON text; `symbols` maps `DKRT_STATE`,
    /// `DKRT_HOST_DIR` and `dyndsp_info` to their byte addresses, the memory the host reads (`mem.cf.peek`) for the load table. After a
    /// `dev.reload` swap the next call answers for the new image. `matches` is false when the image on disk gives other bytes than the
    /// running ones (a hot DSP injection, or an object changed since): the names may be wrong. An image with no patch record is an error.
    pub(super) fn rpc_runtime_maps(&mut self, p: &Params) -> RpcResult {
        let modules_dir = p.opt_str("modules_dir")?.map(Path::new);
        Ok(self.engine.runtime_maps(modules_dir)?)
    }
}
