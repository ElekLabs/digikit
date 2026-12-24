//! The health snapshot: every ten seconds one event with CPU and DSP load, arena free, and (every fourth time) the free firmware heap in KiB.
use super::deadline::Deadline;
use crate::arena;
use crate::dlog::{ev, sink_present, INFO};
use dkrt_sdk::*;

/// The snapshot every ten seconds (blocks), the heap walk in every fourth.
const HEALTH_EVERY: u32 = 15000;

/// When the next snapshot is due, and how many have been taken.
pub(crate) struct HealthSnapshot {
    next: Deadline,
    taken: u32,
}

impl HealthSnapshot {
    pub(crate) const fn new() -> Self {
        HealthSnapshot {
            next: Deadline::at(0),
            taken: 0,
        }
    }

    /// Start the interval at block `now`.
    pub(crate) fn begin(&mut self, now: u32) {
        self.next = Deadline::after(now, HEALTH_EVERY);
    }

    /// One UI pass: take the snapshot when it is due.
    pub(crate) unsafe fn tick(&mut self, now: u32) {
        if self.next.is_due(now) {
            self.next = Deadline::after(now, HEALTH_EVERY);
            self.take();
        }
    }

    unsafe fn take(&mut self) {
        let walk = self.taken % 4 == 0;
        self.taken = self.taken.wrapping_add(1);
        if !sink_present() {
            return;
        }
        let (afree, _) = arena::stats();
        let mut a = [0u32; 5];
        a[3] = afree;
        a[4] = 0xffff_ffff;
        if crate::health::health_present() {
            let mut h: DkrtHealth = core::mem::zeroed();
            crate::health::dkrt_health_light(&mut h, walk);
            a[0] = (h.flags << 16) | h.cpu_x10.min(0xffff);
            a[1] = h.dsp_avg_x10;
            a[2] = h.dsp_max_x10;
            if h.flags & HEALTH_HEAP != 0 {
                a[4] = h.heap_free / 1024;
            }
        }
        ev(logk::HEALTH, INFO, a);
    }
}
