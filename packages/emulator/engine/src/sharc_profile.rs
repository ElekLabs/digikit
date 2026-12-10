//! The answer of `sharc.profile`: DSP instruction counts as raw counters of the profile artifact `dk.profile/1` (packages/dkprof).
//!
//! The engine keeps two sources, both counted in executed instructions and keyed by software (short-word) PC:
//! - the dispatch profile of the fast and block tiers (engine feature `region-profile`): the instructions of each dispatch, credited to the
//!   entry PC of the dispatch (a region or a block, so a count at an entry PC covers the whole region that starts there);
//! - the interpreter's histogram (`SHARC_FAST_HIST`): one count per interpreted instruction, at its own PC.
//!
//! The two are added into one address-keyed series `pc`. Nothing reads EMUCLK or TCOUNT (finding 125: a clock read can change the tier).

use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Host cost of the DSP worker thread (CLOCK_THREAD_CPUTIME_ID and the OS's per-thread counters): the numbers `coupled-run` reports as
/// `dsp_thread_insns_per_audio_s`. A counter the host does not give (the hardware ones: anything but macOS) is `None`, sent as null; a
/// real 0 stays 0.
#[derive(Clone, Copy, Debug, Default)]
pub struct HostCost {
    pub cpu_ns: Option<u64>,
    pub cycles: Option<u64>,
    pub insns: Option<u64>,
}

impl HostCost {
    pub fn since(self, base: Self) -> Self {
        Self {
            cpu_ns: since(self.cpu_ns, base.cpu_ns),
            cycles: since(self.cycles, base.cycles),
            insns: since(self.insns, base.insns),
        }
    }
}

fn since(now: Option<u64>, base: Option<u64>) -> Option<u64> {
    Some(now?.saturating_sub(base?))
}

/// What the worker had counted when `sharc.profile` started counting: later readings subtract it.
#[derive(Clone, Copy, Debug, Default)]
pub struct SharcBase {
    pub blocks: u64,
    pub icount: u64,
    pub idle_skipped: u64,
    pub host: HostCost,
}

/// What the engine counted, as plain numbers.
#[derive(Clone, Debug, Default)]
pub struct SharcCounts {
    /// DSP blocks (frames) the worker handled since it started.
    pub blocks: u64,
    /// Instructions executed in total, and replayed by the idle skip (not counted per PC).
    pub icount: u64,
    pub idle_skipped: u64,
    /// `(entry pc, fast-tier instructions, block-tier instructions)` of every dispatched entry.
    pub regions: Vec<(u32, u64, u64)>,
    /// `(pc, interpreted instructions)`.
    pub hist: Vec<(u32, u64)>,
    /// The engine's own tier counters since the DSP worker started (not since the profile started).
    pub engine: EngineTiers,
    /// Host cost of the DSP worker thread since the profile started.
    pub host: HostCost,
}

/// What the engine ran in each tier since the DSP worker started: tells a zero in `counted` from a DSP that ran nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct EngineTiers {
    pub fast: u64,
    pub block: u64,
    pub interpreted: u64,
    pub idle_skipped: u64,
    pub traps: u64,
}

pub fn profile_json(c: &SharcCounts) -> Value {
    let mut by_pc: BTreeMap<u32, u64> = BTreeMap::new();
    let (mut fast, mut block, mut interpreted) = (0u64, 0u64, 0u64);
    for &(pc, f, b) in &c.regions {
        fast += f;
        block += b;
        *by_pc.entry(pc).or_default() += f + b;
    }
    for &(pc, n) in &c.hist {
        interpreted += n;
        *by_pc.entry(pc).or_default() += n;
    }
    let raw: Vec<Value> = by_pc
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .map(|(pc, n)| json!({"cpu": "sharc", "addr": pc, "count": n, "series": "pc"}))
        .collect();
    json!({
        "clock": {
            "source": "emu.sharc.insn",
            "unit": "insn",
            "sampling": "pc: executed instructions; a fast-tier or block-tier dispatch is credited whole to its entry PC, an interpreted instruction to its own PC; idle-skipped instructions are not counted",
        },
        "blocks": c.blocks,
        "icount": c.icount,
        "idle_skipped": c.idle_skipped,
        "counted": {"fast": fast, "block": block, "interpreted": interpreted},
        "engine_tiers": {
            "fast": c.engine.fast,
            "block": c.engine.block,
            "interpreted": c.engine.interpreted,
            "idle_skipped": c.engine.idle_skipped,
            "traps": c.engine.traps,
        },
        "host": {"cpu_ns": c.host.cpu_ns, "cycles": c.host.cycles, "insns": c.host.insns},
        "raw": raw,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_adds_regions_and_interpreter_counts_by_pc_and_names_what_it_counted() {
        let c = SharcCounts {
            blocks: 3,
            icount: 1000,
            idle_skipped: 400,
            regions: vec![(0x100, 50, 0), (0x200, 0, 30), (0x300, 0, 0)],
            hist: vec![(0x100, 5), (0x180, 2)],
            engine: EngineTiers {
                fast: 60,
                block: 40,
                interpreted: 9,
                idle_skipped: 400,
                traps: 1,
            },
            host: HostCost {
                cpu_ns: Some(7),
                cycles: Some(0),
                insns: None,
            },
        };
        let v = profile_json(&c);
        assert_eq!(v["clock"]["unit"], "insn");
        assert_eq!(v["blocks"], 3);
        assert_eq!(v["counted"]["fast"], 50);
        assert_eq!(v["counted"]["block"], 30);
        assert_eq!(v["counted"]["interpreted"], 7);
        assert_eq!(v["engine_tiers"]["fast"], 60);
        assert_eq!(v["engine_tiers"]["traps"], 1);
        assert_eq!(v["host"]["cpu_ns"], 7);
        assert_eq!(v["host"]["cycles"], 0);
        assert!(v["host"]["insns"].is_null());
        let raw: Vec<(u64, u64)> = v["raw"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                assert_eq!(r["cpu"], "sharc");
                assert_eq!(r["series"], "pc");
                (r["addr"].as_u64().unwrap(), r["count"].as_u64().unwrap())
            })
            .collect();
        // sorted by address; an entry with no instructions is left out
        assert_eq!(raw, vec![(0x100, 55), (0x180, 2), (0x200, 30)]);
    }
}
