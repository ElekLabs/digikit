use super::{code, PlatformTable};
use crate::row::{Row, RowState};
use crate::{Quiet, ReaderClock, RowWriter, STUCK_POLLS};
use dkrt_abi::package::PackageId;

// Taking rows away: a module's rows free at once, a service's rows wait out the grace, sweep, ask whether a service is quiet.
impl PlatformTable<'_> {
    /// Vacates every row `c` leases; they are free at once. Held rows stay (a parked row has no consumer). Returns the rows vacated. Idempotent.
    pub fn vacate_consumer(&mut self, w: &mut impl RowWriter, c: PackageId) -> u32 {
        let mut n = 0;
        for i in 0..self.desc.capacity() as usize {
            let r = &self.rows[i];
            if r.state() == RowState::Leased && r.consumer() == code(c) {
                w.vacate(&self.desc, i as u16);
                self.rows[i] = Row::FREE;
                n += 1;
            }
        }
        n
    }

    /// Vacates every leased and held row `owner` wrote (the service stops): they hold vacant values at once, never the service's memory. A row is free when the descriptor's grace is 0
    /// and the writer has settled; otherwise it is `Retiring` and [`sweep`](PlatformTable::sweep) frees it. Returns the rows vacated. Idempotent.
    pub fn remove_owner(
        &mut self,
        w: &mut impl RowWriter,
        clock: &impl ReaderClock,
        owner: PackageId,
    ) -> u32 {
        let mut n = 0;
        for i in 0..self.desc.capacity() as usize {
            let r = &self.rows[i];
            if !r.live() || r.owner() != code(owner) {
                continue;
            }
            w.vacate(&self.desc, i as u16);
            self.rows[i] = if self.desc.grace() == 0 && w.settled(&self.desc, i as u16) {
                Row::FREE
            } else {
                Row::retiring(code(owner), clock.passes() as u16)
            };
            n += 1;
        }
        n
    }

    /// One UI pass. A retiring row is free when its vacate is settled and `grace` passes have gone by since it; one that is not settled after [`STUCK_POLLS`] passes is stuck and never
    /// used again. Returns the rows freed.
    pub fn sweep(&mut self, w: &mut impl RowWriter, clock: &impl ReaderClock) -> u32 {
        let now = clock.passes() as u16;
        let grace = self.desc.grace() as u16;
        let mut freed = 0;
        for i in 0..self.desc.capacity() as usize {
            if self.rows[i].state() != RowState::Retiring {
                continue;
            }
            let passed = now.wrapping_sub(self.rows[i].since());
            if w.settled(&self.desc, i as u16) {
                if passed >= grace {
                    self.rows[i] = Row::FREE;
                    freed += 1;
                }
            } else if passed >= STUCK_POLLS {
                self.rows[i].stick();
            }
        }
        freed
    }

    /// Whether the rows `p` wrote are idle: `Wait` while one is retiring, `Stuck` when none is retiring and one is stuck, `Yes` otherwise (a module wrote none).
    pub fn quiet(&self, p: PackageId) -> Quiet {
        let mut stuck = false;
        for r in self.rows().iter().filter(|r| r.owner() == code(p)) {
            match r.state() {
                RowState::Retiring => return Quiet::Wait,
                RowState::Stuck => stuck = true,
                _ => {}
            }
        }
        if stuck {
            Quiet::Stuck
        } else {
            Quiet::Yes
        }
    }

    /// `p` is gone with stuck rows: forget it as the owner of those rows, so its id can name another package (a stuck row stays stuck). Returns the rows it named.
    pub fn abandon(&mut self, p: PackageId) -> u32 {
        let mut n = 0;
        for r in self.rows_mut() {
            if r.state() == RowState::Stuck && r.owner() == code(p) {
                r.forget_owner();
                n += 1;
            }
        }
        n
    }
}
