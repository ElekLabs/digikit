//! The restart note: what a software restart leaves in the boot selection record before the reset, and how the next boot settles it.
//!
//! A restart that never came back (a frozen picture, then a black screen: the 2026-12 Syntakt report) leaves nothing a later boot can read: the log and the crash record live in RAM.
//! So the restart puts the reason into the selection record's flags (`sel::FLAG_RESTART_MASK`, bits 4 and 5) with the one record write `leave` makes (`restart::run`), and the next boot
//! settles it (`settle`): it reads the chip's reset status register and tells apart "the reset worked" (this boot began with a software reset) from "it did not" (this boot began with a
//! power-on reset: the restart never came back). The settle clears the bits in the boot's copy of the record and logs nothing yet: the boot's counter write (`safe_mode::count_boot_with`), the write that consumes a one-shot safe flag, or one write of its own (`Settled::finish`, only when a mark existed and the card is writable) puts the clear on the card, and only then is `RESTART_SETTLED` logged, so a boot that dies first leaves the mark for the next one and never reports a false "never came back". A write the card refuses is logged once with `NOT_CLEARED` set in `reason`. A restart on a fresh card creates the record with the mark. The note touches neither the boot counter nor safe mode, and the settings record is not written for it. A register that cannot tell the two apart is logged as unknown,
//! never guessed.
//!
//! The crash handler's resets are not noted: `fault::store_fault` already writes the fault record (`dk/fault`) before it resets, and the next boot reads it.

use crate::platform::PLATFORM;
use crate::selection::{current_with, update_with, Choice};
use crate::{card, dlog};
use dkrt_abi::platform::Platform;
use dkrt_sdk::sel::Record;
use dkrt_sdk::*;

/// What asked for the restart (the `reason` argument of `RESTART_SETTLED`).
pub(crate) const REASON_API: u32 = 1; // `dkrt_restart` called by a module or the menu
pub(crate) const REASON_HOST: u32 = 2; // the host's RESTART command
pub(crate) const REASON_MAILBOX: u32 = 3; // the mailbox RESTART command

/// `RCM.RSR` (MCF5441x reset controller, finding 36 and the bootstrap's own test): bit 5 is a software reset, bit 3 a power-on reset.
const RSR_SOFT: u8 = 0x20;
const RSR_POR: u8 = 0x08;

/// The chip's reset status register, read by the boot that settles a note. A trait beside `Platform` (not a method of it: `Platform`'s file is a boundary file of the service ABI, and a method there
/// would change `SVC_ABI` and with it every committed service object).
pub(crate) trait ResetStatus {
    /// `RCM.RSR` as this boot finds it; `None` when it cannot be read.
    fn reset_status(&self) -> Option<u8>;
}

/// How a noted restart ended (the `outcome` argument of `RESTART_SETTLED`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// This boot began with a software reset: the restart came back.
    Worked = 1,
    /// This boot began with a power-on reset only: the restart never came back.
    NeverCameBack = 2,
    /// The register was not readable, or its bits do not tell the two apart.
    Unknown = 3,
}

/// The outcome of the restart a note records, from the reset status register of the boot that found it. Pure.
pub(crate) fn decide(rsr: Option<u8>) -> Outcome {
    match rsr {
        Some(r) if r & RSR_SOFT != 0 && r & RSR_POR == 0 => Outcome::Worked,
        Some(r) if r & RSR_POR != 0 && r & RSR_SOFT == 0 => Outcome::NeverCameBack,
        _ => Outcome::Unknown,
    }
}

/// Mark the restart `reason` asks for in the selection record the card holds now: one record write (the copy that is not current, `seq + 1`). A card with no record gets one holding the mark (the boot counter's write would create it the same way). Nothing is written when the card holds an unreadable record or the runtime may not write it; the restart goes on either way. Returns the write's status.
pub(crate) unsafe fn leave_with<P: Platform>(p: &P, reason: u32) -> i32 {
    mark_with(p, reason)
}

/// Take the mark back out of the record on the card: a restart that was refused after `leave_with`. Idempotent: no mark, no write.
pub(crate) unsafe fn withdraw_with<P: Platform>(p: &P) -> i32 {
    mark_with(p, 0)
}

unsafe fn mark_with<P: Platform>(p: &P, reason: u32) -> i32 {
    match current_with(p) {
        Choice::Use { record, copy, .. }
            if record.restart_reason() != reason && card::writable() =>
        {
            update_with(p, record.with_restart(reason), copy, true)
        }
        // a fresh card: the record is created with the mark, as the boot counter's write creates it (`update` with no valid copy)
        Choice::Empty if reason != 0 && card::writable() => {
            update_with(p, Record::empty().with_restart(reason), 0, false)
        }
        _ => OK,
    }
}

/// `leave_with` on the device.
pub(crate) unsafe fn leave(reason: u32) -> i32 {
    leave_with(&PLATFORM, reason)
}

/// `withdraw_with` on the device.
pub(crate) unsafe fn withdraw() -> i32 {
    withdraw_with(&PLATFORM)
}

/// Set in the `reason` argument of `RESTART_SETTLED` when the mark could not be taken off the card (a card the runtime may not write): the next boot settles it again.
pub(crate) const NOT_CLEARED: u32 = 0x100;

/// A restart the boot's record marked, settled in the boot's copy of the record but not yet reported: `report` logs it once the clear is on the card (or cannot be).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Settled {
    outcome: Outcome,
    reason: u32,
    seq: u32,
    rsr: Option<u8>,
}

/// The boot's step once it holds the record it started from: read the outcome of the restart the record marks and clear the mark in `rec`. Nothing is logged here: the boot persists the
/// clear (its counter write, or one write of its own) and only then calls `Settled::report`, so that a boot that dies before the clear is on the card logs nothing and the mark is settled again,
/// never reported as a restart that never came back. `None` when the record has no mark.
pub(crate) unsafe fn settle<P: ResetStatus>(p: &P, rec: &mut Record) -> Option<Settled> {
    let reason = rec.restart_reason();
    if reason == 0 {
        return None;
    }
    let seq = rec.seq;
    *rec = rec.with_restart(0);
    let rsr = p.reset_status();
    Some(Settled {
        outcome: decide(rsr),
        reason,
        seq,
        rsr,
    })
}

impl Settled {
    /// Log `RESTART_SETTLED` (warn when the restart never came back, info otherwise; kept in the small ring for a test and a late debug module). `seq` is the marked record's, the one the
    /// restart wrote; `version` is this boot's runtime version. `cleared`: the clear is on the card; else `NOT_CLEARED` is set in `reason`.
    pub(crate) unsafe fn report(self, cleared: bool) {
        let level = if self.outcome == Outcome::NeverCameBack {
            logk::L_WARN << logk::LEVEL_SHIFT
        } else {
            dlog::INFO
        };
        dlog::ev(
            logk::RESTART_SETTLED,
            level | logk::F_KEEP,
            [
                self.outcome as u32,
                self.reason | if cleared { 0 } else { NOT_CLEARED },
                self.seq,
                crate::build_identity::version(),
                self.rsr.map_or(u32::MAX, |r| r as u32),
            ],
        );
    }

    /// Put the clear on the card when the boot's own writes did not (`wrote`: one already did) and report. The boot's record `r` (mark already out) goes to the copy the card does not hold, once, only
    /// on a card the runtime may write; a write that fails reports `NOT_CLEARED`.
    pub(crate) unsafe fn finish<P: Platform>(
        self,
        p: &P,
        r: Record,
        copy: u32,
        valid: bool,
        wrote: bool,
    ) {
        let cleared = wrote || (card::writable() && update_with(p, r, copy, valid) == OK);
        self.report(cleared);
    }
}

#[cfg(test)]
mod tests;
