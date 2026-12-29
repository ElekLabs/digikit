//! What the interrupt and the owner share, in the block that a run takes: which bank is written, the period, the lease and the two banks. Each
//! word has one writer at a time, so no lock is needed.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed, Ordering::SeqCst};

use crate::bank::{Bank, Sample};
use crate::idle::is_idle_loop;
use crate::period::{next_random, Period};

/// The RAM that code runs from: a sample outside it is not read and has no row.
pub const RAM: core::ops::Range<u32> = 0x4000_0000..0x4800_0000;

/// Seconds that a run goes on without a read: nothing measures when nobody looks.
pub const LEASE_SECONDS: u32 = 5;

/// What the interrupt does with the timer after a sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Write this modulus; the write also clears the interrupt flag.
    Modulus(u16),
    /// The lease is out: stop the timer.
    Stop,
}

#[repr(C)]
pub struct Capture {
    active: AtomicU32,
    base: AtomicU32,
    mask: AtomicU32,
    random: AtomicU32,
    lease: AtomicU32,
    banks: [Bank; 2],
}

impl Capture {
    /// Make a capture of a block whose bytes are not set: both banks empty, bank 0 active.
    pub fn reset(&self, rate: u16, period: Period) {
        self.active.store(0, Relaxed);
        self.random.store(0, Relaxed);
        for bank in &self.banks {
            bank.clear();
        }
        self.set_rate(rate, period);
        self.renew(rate);
    }

    /// The period from the next sample on.
    pub fn set_rate(&self, rate: u16, period: Period) {
        self.base.store(u32::from(period.base), Relaxed);
        self.mask.store(u32::from(period.mask), Relaxed);
        self.renew(rate);
    }

    /// A reader is there: [`LEASE_SECONDS`] more.
    pub fn renew(&self, rate: u16) {
        self.lease.store(u32::from(rate) * LEASE_SECONDS, Relaxed);
    }

    pub fn lapsed(&self) -> bool {
        self.lease.load(Relaxed) == 0
    }

    /// The modulus for the next period.
    #[inline(always)]
    pub fn modulus(&self) -> u16 {
        let random = next_random(self.random.load(Relaxed));
        self.random.store(random, Relaxed);
        Period {
            base: self.base.load(Relaxed) as u16,
            mask: self.mask.load(Relaxed) as u16,
        }
        .modulus(random)
    }

    /// One sample of the interrupt: the interrupted address and status register. `code` reads the word at an address of [`RAM`].
    #[inline(always)]
    pub fn take(&self, pc: u32, sr: u16, code: impl Fn(u32) -> u16) -> Next {
        let lease = self.lease.load(Relaxed);
        if lease == 0 {
            return Next::Stop;
        }
        self.lease.store(lease - 1, Relaxed);
        let in_handler = sr & 0x0700 != 0;
        let sample = if !RAM.contains(&pc) {
            Sample::Outside
        } else if !in_handler && is_idle_loop(pc, code) {
            Sample::Idle
        } else {
            Sample::Code(pc)
        };
        self.active_bank().record(sample, in_handler);
        if lease == 1 {
            Next::Stop
        } else {
            Next::Modulus(self.modulus())
        }
    }

    #[inline(always)]
    fn active_bank(&self) -> &Bank {
        &self.banks[(self.active.load(Relaxed) & 1) as usize]
    }

    /// The bank that the interrupt does not write: the last closed window.
    pub fn closed_bank(&self) -> &Bank {
        &self.banks[(!self.active.load(Relaxed) & 1) as usize]
    }

    /// End the window: empty the other bank, then make it the active one with one store. A sample is in the old window or in the
    /// new one, never in both and never lost. Answers the rows of the closed window, which stays until the next call.
    pub fn close(&self) -> usize {
        let next = !self.active.load(Relaxed) & 1;
        self.banks[next as usize].clear();
        self.active.store(next, SeqCst);
        self.closed_bank().compact()
    }
}

#[cfg(test)]
mod tests;
