//! The events the guest side reports, typed. The plumbing turns each into the wire event (`kind`, `data`) and adds the session,
//! epoch and position.

use serde_json::{Value, json};

/// Where the guest was when an event happened.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stamp {
    pub epoch: u64,
    pub icount: u64,
    pub elapsed: u64,
}

/// How a restart after a guest reset went.
#[derive(Clone, Debug)]
pub enum CpuReset {
    /// A cold boot of the same image started.
    ColdBootStarted,
    /// The guest reset again before its boot reached ready.
    DuringBoot { count: u32 },
    /// No restart: `reason` says why, `count` is the boot-loop count when that was the reason.
    Unsupported { reason: String, count: Option<u32> },
}

#[derive(Clone, Debug)]
pub enum EngineEvent {
    AudioUnavailable {
        reason: String,
    },
    FlashBooted {
        sha256: String,
    },
    FlashInvalid {
        reason: String,
    },
    CpuReset(CpuReset),
    CardStarted,
    CardReady {
        report: Value,
    },
    CardError {
        message: String,
    },
    SessionChanged {
        reason: &'static str,
    },
    /// A load started the session: the plumbing raises its session counter to at least 1, then reports `session.changed`.
    SessionStarted {
        reason: &'static str,
    },
    /// A stepping boot job ended.
    FirmwareLoaded {
        ok: bool,
        seconds: f64,
    },
    /// A firmware load applied in place, without a boot job.
    FirmwareHotLoaded {
        start_used: Value,
    },
    /// A cold boot on its worker ended.
    FirmwareBootLoaded {
        ok: bool,
        seconds: f64,
        cancelled: bool,
        error: Option<String>,
        /// Of `seconds`: starting the DSP engine; none when the boot failed.
        dsp_start_seconds: Option<f64>,
        /// The DSP start took a stored initialised state.
        dsp_start_reused: bool,
    },
    Mode {
        mode: &'static str,
    },
    /// The idle gate put the guest to sleep (`idle: true`) or woke it.
    Idle {
        idle: bool,
    },
    Halt {
        reason: String,
    },
    StallEnd {
        hits: u64,
    },
    Underrun {
        new: u64,
        total: u64,
    },
    ScenarioDone {
        report: Value,
    },
    Fault {
        error: String,
        pc: u32,
        cpu_state: String,
    },
    Stall {
        hits: u64,
        stalled_ms: u64,
        pc: u32,
        cpu_state: String,
    },
    Guard {
        label: String,
        pc: u32,
        addr: u32,
        size: u8,
        hit_icount: u64,
        total: u64,
    },
}

impl EngineEvent {
    /// The event's `kind` and the fields it adds to the common ones.
    pub fn wire(self) -> (&'static str, Value) {
        match self {
            Self::AudioUnavailable { reason } => ("audio.unavailable", json!({"reason": reason})),
            Self::FlashBooted { sha256 } => ("flash.booted", json!({"sha256": sha256})),
            Self::FlashInvalid { reason } => ("flash.invalid", json!({"reason": reason})),
            Self::CpuReset(CpuReset::ColdBootStarted) => {
                ("cpu.reset", json!({"restart": "cold boot started"}))
            }
            Self::CpuReset(CpuReset::DuringBoot { count }) => {
                ("cpu.reset", json!({"during_boot": true, "count": count}))
            }
            Self::CpuReset(CpuReset::Unsupported {
                reason,
                count: None,
            }) => (
                "cpu.reset",
                json!({"restart": "unsupported", "reason": reason}),
            ),
            Self::CpuReset(CpuReset::Unsupported {
                reason,
                count: Some(count),
            }) => (
                "cpu.reset",
                json!({"restart": "unsupported", "reason": reason, "count": count}),
            ),
            Self::CardStarted => ("card.started", json!({})),
            Self::CardReady { report } => ("card.ready", report),
            Self::CardError { message } => ("card.error", json!({"message": message})),
            Self::SessionChanged { reason } | Self::SessionStarted { reason } => {
                ("session.changed", json!({"reason": reason}))
            }
            Self::FirmwareLoaded { ok, seconds } => {
                ("firmware.loaded", json!({"ok": ok, "seconds": seconds}))
            }
            Self::FirmwareHotLoaded { start_used } => (
                "firmware.loaded",
                json!({"ok": true, "start_used": start_used}),
            ),
            Self::FirmwareBootLoaded {
                ok,
                seconds,
                cancelled,
                error,
                dsp_start_seconds,
                dsp_start_reused,
            } => (
                "firmware.loaded",
                json!({"ok": ok, "seconds": seconds, "cancelled": cancelled, "error": error,
                    "dsp_start_seconds": dsp_start_seconds, "dsp_start_reused": dsp_start_reused}),
            ),
            Self::Mode { mode } => ("mode", json!({"mode": mode})),
            Self::Idle { idle } => ("idle", json!({"idle": idle})),
            Self::Halt { reason } => ("halt", json!({"reason": reason})),
            Self::StallEnd { hits } => ("stall.end", json!({"mainloop_hits": hits})),
            Self::Underrun { new, total } => ("underrun", json!({"new": new, "total": total})),
            Self::ScenarioDone { report } => ("scenario.done", json!({"report": report})),
            Self::Fault {
                error,
                pc,
                cpu_state,
            } => (
                "fault",
                json!({"error": error, "pc": pc, "cpu_state": cpu_state}),
            ),
            Self::Stall {
                hits,
                stalled_ms,
                pc,
                cpu_state,
            } => (
                "stall",
                json!({"mainloop_hits": hits, "stalled_ms": stalled_ms, "pc": pc,
                       "cpu_state": cpu_state}),
            ),
            Self::Guard {
                label,
                pc,
                addr,
                size,
                hit_icount,
                total,
            } => (
                "guard",
                json!({"label": label, "pc": pc, "addr": addr, "size": size,
                       "hit_icount": hit_icount, "total": total}),
            ),
        }
    }
}

/// Where the engine sends its events. The plumbing implements it: it names the event, adds the session and forwards it to the
/// subscribers.
pub trait EngineEvents {
    fn emit(&self, at: Stamp, event: EngineEvent);
}
