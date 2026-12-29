//! Guest code coverage across runtimes: the ranges to record, armed in every runtime installed from now on, and the hits of the runtimes
//! that were replaced since the last dump (a reload starts a new core, which records from empty).
//!
//! A load with ranges set restores the snapshot like any other: the runtime installed is armed after the restore (`Cpu::coverage_start` evicts
//! the cached decodes of the ranges, so a warm range is recorded when it next runs). Boot and init code that the snapshot skips is not recorded.
//!
//! Hits are raw addresses, and a load generation (one installed runtime) can place its code anywhere: the hits of each replaced runtime stay
//! apart, tagged with the generation that ran them, so a caller never resolves them against the load table of another generation.

use std::collections::BTreeSet;

use super::*;

/// What a dump holds: the running runtime's hits and, apart, those of each runtime replaced since the last dump.
#[derive(Debug, PartialEq, Eq)]
pub struct CoverageDump {
    /// The generation of the running runtime (the number of installs before it).
    pub generation: u64,
    /// The ranges being recorded; empty when the recording is off. A client reads it to leave another's recording alone.
    pub ranges: Vec<(u32, u32)>,
    /// The start addresses the running runtime ran, ascending.
    pub hits: Vec<u32>,
    /// `(generation, hits)` of each replaced runtime that ran something in the ranges, oldest first.
    pub retired: Vec<(u64, Vec<u32>)>,
}

/// What to record and what replaced runtimes saw. Off while `ranges` is empty.
#[derive(Default)]
pub(super) struct Recording {
    ranges: Vec<(u32, u32)>,
    retired: Vec<(u64, BTreeSet<u32>)>,
    generation: u64,
}

impl Recording {
    pub(super) fn arm(&self, runtime: &mut Runtime) {
        if !self.ranges.is_empty() {
            runtime.coverage_start(&self.ranges);
        }
    }

    /// Record `ranges` from now on and forget every hit seen so far (an empty list is off).
    fn start(&mut self, ranges: &[(u32, u32)]) {
        self.ranges = ranges.iter().copied().filter(|&(lo, hi)| lo < hi).collect();
        self.retired.clear();
    }

    /// The runtime of the current generation is replaced; `hits` are what it ran.
    fn retire(&mut self, hits: Vec<u32>) {
        if !hits.is_empty() {
            self.retired
                .push((self.generation, hits.into_iter().collect()));
        }
        self.generation += 1;
    }

    /// The dump of the running runtime's `hits` and the retired ones. `reset` drops the retired hits (the caller re-arms the running core).
    fn dump(&mut self, hits: Vec<u32>, reset: bool) -> CoverageDump {
        let retired = if reset {
            std::mem::take(&mut self.retired)
        } else {
            self.retired.clone()
        };
        CoverageDump {
            generation: self.generation,
            ranges: self.ranges.clone(),
            hits,
            retired: retired
                .into_iter()
                .map(|(g, h)| (g, h.into_iter().collect()))
                .collect(),
        }
    }
}

impl Engine {
    /// Record which ColdFire instructions run in the `[lo, hi)` ranges, from the install on: they are kept for every runtime installed from now
    /// on and the running one restarts. Earlier hits are dropped. No firmware needed.
    pub fn coverage_start(&mut self, ranges: &[(u32, u32)]) {
        self.coverage.start(ranges);
        if let Some(r) = self.runtime.as_mut() {
            if self.coverage.ranges.is_empty() {
                r.coverage_stop();
            } else {
                r.coverage_start(&self.coverage.ranges);
            }
        }
    }

    /// Stop recording and drop every hit, those carried from replaced runtimes and those of the running core: a later dump is empty.
    pub fn coverage_stop(&mut self) {
        self.coverage_start(&[]);
    }

    /// The instructions run in the ranges since the start or the last reset, by runtime. `reset` begins the next window: the hits are
    /// dropped and the running core decodes its code again, so the next window sees it run.
    pub fn coverage_dump(&mut self, reset: bool) -> CoverageDump {
        let hits = self
            .runtime
            .as_ref()
            .map(|r| r.coverage_hits())
            .unwrap_or_default();
        let dump = self.coverage.dump(hits, reset);
        if reset && let Some(r) = self.runtime.as_mut() {
            self.coverage.arm(r);
        }
        dump
    }

    /// Keep what the running runtime recorded before it is replaced.
    pub(super) fn retire_coverage(&mut self) {
        if let Some(r) = self.runtime.as_ref() {
            self.coverage.retire(r.coverage_hits());
        }
    }
}

#[cfg(test)]
mod tests;
