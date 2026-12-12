//! Guest code coverage across runtimes: the ranges to record, armed in every runtime installed from now on, and the hits of the runtimes
//! that were replaced since the last dump (a reload starts a new core, which records from empty).

use std::collections::BTreeSet;

use super::*;

/// What to record and what replaced runtimes saw. Off while `ranges` is empty.
#[derive(Default)]
pub(super) struct Recording {
    ranges: Vec<(u32, u32)>,
    carried: BTreeSet<u32>,
}

impl Recording {
    pub(super) fn arm(&self, runtime: &mut Runtime) {
        if !self.ranges.is_empty() {
            runtime.coverage_start(&self.ranges);
        }
    }
}

impl Engine {
    /// Record which ColdFire instructions run in the `[lo, hi)` ranges, from boot on: they are kept for every runtime installed from now
    /// on and the running one restarts. Earlier hits are dropped. No firmware needed.
    pub fn coverage_start(&mut self, ranges: &[(u32, u32)]) {
        self.coverage.ranges = ranges.iter().copied().filter(|&(lo, hi)| lo < hi).collect();
        self.coverage.carried.clear();
        if let Some(r) = self.runtime.as_mut() {
            if self.coverage.ranges.is_empty() {
                r.coverage_stop();
            } else {
                r.coverage_start(&self.coverage.ranges);
            }
        }
    }

    pub fn coverage_stop(&mut self) {
        self.coverage_start(&[]);
    }

    /// The start addresses of the instructions run in the ranges since the start or the last reset, ascending, across runtimes. `reset`
    /// begins the next window: the hits are dropped and the running core decodes its code again, so the next window sees it run.
    pub fn coverage_dump(&mut self, reset: bool) -> Vec<u32> {
        let mut hits = self.coverage.carried.clone();
        if let Some(r) = self.runtime.as_ref() {
            hits.extend(r.coverage_hits());
        }
        if reset {
            self.coverage.carried.clear();
            if let Some(r) = self.runtime.as_mut() {
                self.coverage.arm(r);
            }
        }
        hits.into_iter().collect()
    }

    /// Keep what the running runtime recorded before it is replaced.
    pub(super) fn retire_coverage(&mut self) {
        if let Some(r) = self.runtime.as_ref() {
            self.coverage.carried.extend(r.coverage_hits());
        }
    }
}
