//! ColdFire host-time and PC profile (recording starts at run time with `set_cf_profile(true)` on the MAIN
//! runtime (feature `cf-profile`) or `PeerCpu::set_profile(true)`; one table type serves both cores):
//! which execution path (RAM-clear batch, `run_fast` including fused loops,
//! `step_once`, the analytic idle skip) the instructions and the host time go
//! to, and a PC histogram (one sample every `Sampling::interval` instructions,
//! counted across both paths; the idle skip weighted by instructions skipped).

use std::collections::HashMap;

use serde_json::{Value, json};

pub const PATHS: [&str; 4] = ["ram_clear", "run_fast", "step_once", "idle_skip"];

/// Instructions per PC sample of the main core when a client names none.
pub const DEFAULT_INTERVAL: u32 = 64;
/// The longest interval a client may ask for; the shortest is 1 (every instruction).
pub const MAX_INTERVAL: u32 = 1 << 20;

/// How a profile records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sampling {
    /// Instructions per PC sample.
    pub interval: u32,
    /// Also time the execution paths and count why `run_fast` returned and what the fused loops did; without it only the
    /// samples and the instructions per path are recorded, and the host thread clock is not read.
    pub timing: bool,
}

impl Sampling {
    pub const fn main() -> Self {
        Self {
            interval: DEFAULT_INTERVAL,
            timing: true,
        }
    }

    /// The second core samples every instruction: its counts are exact.
    pub const fn peer() -> Self {
        Self {
            interval: 1,
            timing: true,
        }
    }
}

impl Default for Sampling {
    fn default() -> Self {
        Self::main()
    }
}

#[derive(Default)]
pub struct CfProf {
    pub sampling: Sampling,
    /// Instructions since the last sample.
    pending: u32,
    pub ns: [u64; 4],
    pub insns: [u64; 4],
    pub calls: [u64; 4],
    /// PC -> weight in instructions.
    pub samples: HashMap<u32, u64>,
    pub idle_samples: HashMap<u32, u64>,
    /// Why `run_fast` returned: budget, pc range, observed pc, overflow,
    /// error, tick limit, exception/state, mmio, ipl.
    pub exits: [u64; 10],
    pub exit_pcs: HashMap<u32, u64>,
    /// Fused loop head -> (calls, instructions, host ns).
    pub fused: HashMap<u32, (u64, u64, u64)>,
}

impl CfProf {
    pub fn new(sampling: Sampling) -> Self {
        Self {
            sampling,
            ..Self::default()
        }
    }

    /// `ran` instructions from `pc` on are about to run: sample `pc` when an interval is full, with all that ran since the
    /// last sample as its weight.
    #[inline(always)]
    pub fn tick(&mut self, pc: u32, ran: u32) {
        self.pending += ran;
        if self.pending >= self.sampling.interval {
            self.sample(pc, u64::from(self.pending));
            self.pending = 0;
        }
    }

    pub fn add(&mut self, path: usize, ns: u64, insns: u64) {
        self.ns[path] += ns;
        self.insns[path] += insns;
        self.calls[path] += 1;
    }
    pub fn sample(&mut self, pc: u32, weight: u64) {
        *self.samples.entry(pc).or_default() += weight;
    }
    pub fn exit(&mut self, reason: usize, pc: u32) {
        self.exits[reason] += 1;
        if reason == 2 || reason == 7 {
            *self.exit_pcs.entry(pc).or_default() += 1;
        }
    }
    pub fn fused_add(&mut self, head: u32, insns: u64, ns: u64) {
        let e = self.fused.entry(head).or_default();
        e.0 += 1;
        e.1 += insns;
        e.2 += ns;
    }
    pub fn sample_idle(&mut self, pc: u32, weight: u64) {
        *self.idle_samples.entry(pc).or_default() += weight;
    }
    pub fn report(&self) -> Value {
        let top = |map: &HashMap<u32, u64>| {
            let mut rows: Vec<_> = map.iter().map(|(pc, w)| (*pc, *w)).collect();
            rows.sort_by_key(|row| std::cmp::Reverse(row.1));
            rows.truncate(400);
            rows.into_iter()
                .map(|(pc, w)| json!([format!("{pc:#x}"), w]))
                .collect::<Vec<_>>()
        };
        let paths: Vec<Value> = PATHS
            .iter()
            .enumerate()
            .map(|(i, name)| {
                json!({"path": name, "host_ns": self.ns[i], "instructions": self.insns[i],
                       "calls": self.calls[i]})
            })
            .collect();
        let fused: Vec<Value> = self
            .fused
            .iter()
            .map(|(h, (c, i, n))| json!([format!("{h:#x}"), c, i, n]))
            .collect();
        json!({"interval": self.sampling.interval, "timing": self.sampling.timing, "fused": fused, "exits": self.exits, "exit_pcs": top(&self.exit_pcs), "paths": paths, "pc_samples": top(&self.samples),
               "idle_pc": top(&self.idle_samples)})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every(interval: u32) -> CfProf {
        CfProf::new(Sampling {
            interval,
            timing: false,
        })
    }

    #[test]
    fn a_sample_stands_for_all_that_ran_since_the_last_one() {
        let mut prof = every(4);
        for pc in [10, 12, 14, 16, 18] {
            prof.tick(pc, 1);
        }
        // a fused loop that runs past an interval is one sample of its head
        prof.tick(20, 100);
        assert_eq!(prof.samples, HashMap::from([(16, 4), (20, 101)]));
    }

    #[test]
    fn an_interval_of_one_counts_every_instruction() {
        let mut prof = every(1);
        prof.tick(10, 1);
        prof.tick(10, 1);
        assert_eq!(prof.samples, HashMap::from([(10, 2)]));
    }
}
