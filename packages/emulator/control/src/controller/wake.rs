//! Which requests wake a guest the idle gate left standing: every one that writes, and any that this list does not know.

use super::*;

/// The requests that only read: a poll, a peek, a report. They answer from the state the guest stands in, so they do not wake it. A request
/// that can change any state is not here, even when a call without parameters only reads (`cf.profile`, `sharc.profile`,
/// `sharc.tier_report`, `watchdog.config`, `cpu.exceptions`): it wakes. `run.idle` is listed because its own handler wakes the guest
/// when it changes the gate. The polls (`status`, `diagnostics`, `audio.report`) finish the audio blocks the guest already asked for and
/// hand them to the sink; they start no work.
const READS: &[&str] = &[
    "status",
    "profile.capabilities",
    "run.idle",
    "inputs.recorded",
    "framebuffer.get",
    "leds.get",
    "mem.cf.peek",
    "mem.peer.peek",
    "flash.status",
    "flash.read",
    "runtime.maps",
    "guard.report",
    "pc.probe.report",
    "diagnostics",
    "audio.report",
    "state.digest",
    "dsp.peek",
    "dsp.peek_word",
    "card.status",
    "card.folder",
    "card.device_folder",
];

impl Controller {
    /// Wake the guest for the request `method` (one that writes, or an unknown one).
    pub(super) fn wake_for_rpc(&mut self, method: &str) {
        if !READS.contains(&method) {
            self.engine.wake_idle();
        }
    }

    /// `run.idle {enabled?, hold_s?}`: switch the idle gate and report it. The gate stops the guest while the transport is stopped, the
    /// output is silent and no input waits, for `hold_s` emulated seconds; any request that writes, any input and the end of a pause
    /// wake it. A call with no parameter only reads.
    pub(super) fn rpc_run_idle(&mut self, p: &Params) -> RpcResult {
        let enabled = p.opt_bool("enabled")?;
        let hold = p.opt_f64("hold_s")?;
        if hold.is_some_and(|hold| !hold.is_finite() || hold < 0.0) {
            return Err(RpcError::bad_params(
                "hold_s is a number of seconds, 0 or more",
            ));
        }
        if enabled.is_some() || hold.is_some() {
            let enabled = enabled.unwrap_or_else(|| self.engine.idle_status().enabled);
            self.engine.configure_idle(enabled, hold);
        }
        Ok(self.idle_json())
    }

    /// The gate as `status` and `run.idle` report it.
    pub(super) fn idle_json(&mut self) -> Value {
        let idle = self.engine.idle_status();
        json!({
            "enabled": idle.enabled,
            "idle": idle.asleep,
            "hold_s": idle.hold_s,
            "supported": idle.unsupported.is_none(),
            "reason": idle.unsupported,
        })
    }
}
