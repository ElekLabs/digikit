//! Panel input on its way to the guest: the packets the host queued, the guest time of the next try to
//! write them into the UART receive ring, and the receive interrupt that waits to be taken.

use std::collections::VecDeque;

/// The panel UART's rate, `uart8_init(156250)` as read in each image's only call of it (`move.l #0x2625a` before the `jsr`): DT2 1.17
/// at 0x400cca7c, DN2 1.12 at 0x400ceeb0, Syntakt 1.42 at 0x40082600.
const PANEL_BAUD: u64 = 156_250;
/// One packet on that wire: two bytes of ten bits.
const PACKET_BITS: u64 = 20;
/// Bytes the host may queue.
const CAPACITY: usize = 1024;
/// The snapshot section. A snapshot without it has the older layout (`snap_load_legacy`).
const SECTION: &str = "INP2";

#[derive(Debug)]
pub(crate) struct PanelInput {
    /// Whole packets, header then value.
    queue: VecDeque<u8>,
    /// The instruction count from which the next try is due: at least one packet time after the last.
    due: u64,
    /// The ring holds new bytes and the guest has not taken the interrupt for them.
    irq_pending: bool,
    /// The wait after a try, whatever it wrote: the time one packet takes on the wire. The firmware empties its whole ring in one
    /// receive interrupt, so a panel could not offer the next packet any sooner.
    interval: u64,
}

impl PanelInput {
    pub(crate) fn new(ips: u64) -> Self {
        Self {
            queue: VecDeque::new(),
            due: 0,
            irq_pending: false,
            interval: ips * PACKET_BITS / PANEL_BAUD,
        }
    }

    /// Queued packets, and one more while an interrupt waits.
    pub(crate) fn pending(&self) -> usize {
        self.queue.len() + usize::from(self.irq_pending)
    }

    /// The queued bytes.
    #[cfg(test)]
    pub(crate) fn bytes(&self) -> Vec<u8> {
        self.queue.iter().copied().collect()
    }

    pub(crate) fn irq_pending(&self) -> bool {
        self.irq_pending
    }

    /// Whether `packets` more fit in the queue.
    pub(crate) fn has_room(&self, packets: usize) -> bool {
        self.queue.len().saturating_add(packets.saturating_mul(2)) <= CAPACITY
    }

    /// Queue one packet at instruction `now`. The first of an empty queue is due at once, or one packet time after the last try if
    /// that is later; a later one goes with it.
    pub(crate) fn push(&mut self, header: u8, value: u8, now: u64) -> Result<(), String> {
        if !self.has_room(1) {
            return Err("panel input queue full".into());
        }
        if self.queue.is_empty() {
            self.due = self.due.max(now);
        }
        self.queue.extend([header, value]);
        Ok(())
    }

    /// Instructions from `now` to the next try (`Some(0)`: due now). `None`: nothing queued, or the interrupt for the last write
    /// still waits.
    pub(crate) fn due_in(&self, now: u64) -> Option<u64> {
        (!self.irq_pending && !self.queue.is_empty()).then(|| self.due.saturating_sub(now))
    }

    /// Whether the step at `now` has work here: a write that is due, or an interrupt to offer.
    pub(crate) fn wants_step(&self, now: u64) -> bool {
        self.irq_pending || self.due_in(now) == Some(0)
    }

    /// The guest cannot take a write at `now`: try again one packet time later.
    pub(crate) fn retry(&mut self, now: u64) {
        self.due = now.saturating_add(self.interval);
    }

    /// Take the whole packets that fit in `free` bytes of the guest's ring, to write them now. When some were taken their interrupt
    /// is pending. The next try, for what stays behind or comes later, is one packet time after `now`.
    pub(crate) fn take(&mut self, free: usize, now: u64) -> Vec<u8> {
        let bytes = (free & !1).min(self.queue.len());
        let taken: Vec<u8> = self.queue.drain(..bytes).collect();
        self.irq_pending |= !taken.is_empty();
        self.retry(now);
        taken
    }

    /// The guest took the receive interrupt.
    pub(crate) fn irq_taken(&mut self) {
        self.irq_pending = false;
    }

    pub(crate) fn snap_save(&self, w: &mut periph::snap::Writer) {
        w.tag(SECTION);
        w.bytes(&self.queue.iter().copied().collect::<Vec<_>>());
        w.bool(self.irq_pending);
        w.u64(self.due);
    }

    /// Read the section `snap_save` writes; `false` when the next bytes are not it.
    pub(crate) fn snap_load(
        &mut self,
        r: &mut periph::snap::Reader<'_>,
    ) -> periph::snap::Result<bool> {
        if !r.tag_if(SECTION) {
            return Ok(false);
        }
        self.queue = r.bytes()?.iter().copied().collect();
        self.irq_pending = r.bool()?;
        self.due = r.u64()?;
        Ok(true)
    }

    /// The layout before the due tick (kept for ready snapshots): queue and interrupt flag, without a tag. Waiting packets are due
    /// at `now`. The queue's length prefix (at most 1024) cannot read as the section tag.
    pub(crate) fn snap_load_legacy(
        &mut self,
        r: &mut periph::snap::Reader<'_>,
        now: u64,
    ) -> periph::snap::Result<()> {
        self.queue = r.bytes()?.iter().copied().collect();
        self.irq_pending = r.bool()?;
        self.due = now;
        Ok(())
    }
}

/// What a waiting receive interrupt of `level` (0: masked at the interrupt controller) means for a guest whose priority mask is
/// `ipl`: `None` when the guest can take it now; else the level under which a batch of plain instructions must end so that it is
/// offered at that instruction (0: only a write to the controller can free it, and such a write ends a batch itself).
pub(crate) fn batch_level(level: u8, ipl: u16) -> Option<u8> {
    (level == 0 || ipl >= u16::from(level)).then_some(level)
}

#[cfg(test)]
mod tests;
