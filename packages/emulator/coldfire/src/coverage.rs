//! Guest code coverage: which instructions of chosen address ranges the core executed since `start`.
//!
//! Recording rides on the decode cache. An instruction is decoded on its first execution (`Cpu::fetch_miss`, the only decode on the
//! execute path), so "decoded since `start`" is "executed since `start`", provided `start` evicts the cached decodes of its ranges.
//! The hit path (`Cpu::step_inline`) is untouched; only the cold miss path asks `record`.

use std::collections::BTreeSet;

/// The recording state of one core. Not machine state: two cores compare equal whatever each has recorded.
#[derive(Clone, Debug, Default)]
pub(crate) struct Coverage {
    /// `[lo, hi)` ranges being recorded; empty when off.
    ranges: Vec<(u32, u32)>,
    /// Start addresses of the instructions executed inside the ranges.
    hits: BTreeSet<u32>,
}

impl PartialEq for Coverage {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Coverage {
    /// Record the ranges from now on, with no hits. Empty or inverted ranges are dropped.
    pub(crate) fn start(&mut self, ranges: &[(u32, u32)]) {
        self.ranges = ranges.iter().copied().filter(|&(lo, hi)| lo < hi).collect();
        self.hits.clear();
    }

    /// Off, and every hit dropped.
    pub(crate) fn stop(&mut self) {
        self.ranges.clear();
        self.hits.clear();
    }

    pub(crate) fn ranges(&self) -> &[(u32, u32)] {
        &self.ranges
    }

    #[inline(always)]
    pub(crate) fn active(&self) -> bool {
        !self.ranges.is_empty()
    }

    /// Note an instruction decoded at `pc`.
    pub(crate) fn record(&mut self, pc: u32) {
        if self.ranges.iter().any(|&(lo, hi)| pc >= lo && pc < hi) {
            self.hits.insert(pc);
        }
    }

    pub(crate) fn hits(&self) -> Vec<u32> {
        self.hits.iter().copied().collect()
    }
}

#[cfg(test)]
mod tests;
