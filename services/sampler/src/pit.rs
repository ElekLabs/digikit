//! PIT1 as the timer of the sampler: what a run takes of the chip, and giving it back as found (MCF54418 reference manual, chapters 9, 17
//! and 38). The firmware uses PIT1 only for a polled wait that no path of these devices calls; a timer that is running is never taken.

/// The registers and the vector word, by address. The device's implementation is volatile access; a test gives a fake.
pub trait Regs {
    fn read8(&self, at: u32) -> u8;
    fn read16(&self, at: u32) -> u16;
    fn read32(&self, at: u32) -> u32;
    fn write8(&self, at: u32, value: u8);
    fn write16(&self, at: u32, value: u16);
    fn write32(&self, at: u32, value: u32);
}

pub const PCSR: u32 = 0xfc08_4000;
pub const PMR: u32 = 0xfc08_4002;
/// Interrupt controller 2: source 14 is PIT1, vector 206.
pub const IMRL: u32 = 0xfc05_000c;
pub const SIMR: u32 = 0xfc05_001c;
pub const CIMR: u32 = 0xfc05_001d;
pub const ICR: u32 = 0xfc05_004e;
pub const SOURCE: u8 = 14;
pub const VECTOR: u32 = 206;
/// Peripheral slot 33 of the power management: a set bit of the status register is a stopped clock.
pub const PPMSR0: u32 = 0xfc04_002c;
pub const PPMCR0: u32 = 0xfc04_002d;
pub const PPMHR0: u32 = 0xfc04_0030;
pub const SLOT: u8 = 33;
const SLOT_BIT: u32 = 1 << (SLOT - 32);

/// The interrupt level: above the audio handler (5), so that it is seen; the longest work it delays is one sample.
pub const LEVEL: u8 = 6;

const EN: u16 = 0x01;
const RLD: u16 = 0x02;
const PIF: u16 = 0x04;
const PIE: u16 = 0x08;
const RUN: u16 = (crate::period::PRESCALE << 8) | PIE | PIF | RLD | EN;

/// What the chip held before a run took PIT1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    clock_off: bool,
    control: u16,
    modulus: u16,
    level: u8,
    masked: bool,
    vector: u32,
}

/// A claimed PIT1 that sends its interrupt to our handler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pit1 {
    /// The address of the vector word of PIT1.
    slot: u32,
    handler: u32,
    found: Found,
}

fn clock_on<R: Regs>(regs: &R) -> bool {
    let off = regs.read32(PPMHR0) & SLOT_BIT != 0;
    if off {
        regs.write8(PPMCR0, SLOT);
    }
    off
}

fn clock_back<R: Regs>(regs: &R, was_off: bool) {
    if was_off {
        regs.write8(PPMSR0, SLOT);
    }
}

impl Pit1 {
    /// Point the vector at `handler` and start the timer. `None`: somebody else runs PIT1, and nothing changed. The caller masks
    /// interrupts. `table` is the address of the vector table.
    pub fn claim<R: Regs>(regs: &R, table: u32, handler: u32, modulus: u16) -> Option<Self> {
        let clock_off = clock_on(regs);
        let control = regs.read16(PCSR);
        let level = regs.read8(ICR);
        if control & EN != 0 {
            clock_back(regs, clock_off);
            return None;
        }
        let slot = table + VECTOR * 4;
        let found = Found {
            clock_off,
            control,
            modulus: regs.read16(PMR),
            level,
            masked: regs.read32(IMRL) & (1 << SOURCE) != 0,
            vector: regs.read32(slot),
        };
        regs.write32(slot, handler);
        regs.write8(ICR, LEVEL);
        regs.write16(PMR, modulus);
        regs.write16(PCSR, RUN);
        regs.write8(CIMR, SOURCE);
        Some(Self {
            slot,
            handler,
            found,
        })
    }

    /// Whether the timer and its vector are still as the run set them. A stopped timer after the handler's own stop is ours too:
    /// `stopped` says that this is expected.
    pub fn held<R: Regs>(&self, regs: &R, stopped: bool) -> bool {
        let control = regs.read16(PCSR) & !PIF;
        regs.read32(self.slot) == self.handler
            && (control == RUN & !PIF || (stopped && control == 0))
    }

    /// The interrupt's acknowledge and next period in one write.
    #[inline(always)]
    pub fn next<R: Regs>(regs: &R, modulus: u16) {
        regs.write16(PMR, modulus);
    }

    /// The interrupt's own stop.
    #[inline(always)]
    pub fn stop<R: Regs>(regs: &R) {
        regs.write16(PCSR, 0);
    }

    /// Give everything back, the caller masking interrupts: interrupt off and timer stopped, flag cleared, source masked, old
    /// vector and registers. Only then may the handler's code go. A part that somebody else has changed is left as it is.
    pub fn release<R: Regs>(self, regs: &R) {
        let control = regs.read16(PCSR) & !PIF;
        let ours = control == RUN & !PIF || control == 0;
        if ours {
            regs.write16(PCSR, 0);
            regs.write16(PCSR, PIF);
        }
        regs.write8(SIMR, SOURCE);
        regs.write8(ICR, self.found.level);
        if regs.read32(self.slot) == self.handler {
            regs.write32(self.slot, self.found.vector);
        }
        if !self.found.masked {
            regs.write8(CIMR, SOURCE);
        }
        if ours {
            regs.write16(PMR, self.found.modulus);
            regs.write16(PCSR, self.found.control & !PIF);
            clock_back(regs, self.found.clock_off);
        }
    }
}

#[cfg(test)]
mod tests;
