//! The restart note: what a software restart leaves in the boot selection record before the reset, and how the next boot settles it.
//!
//! A restart that never came back (a frozen picture, then a black screen: the 2026-12 Syntakt report) leaves nothing a later boot can read: the log and the crash record live in RAM.
//! So the restart puts the reason into the selection record's flags (`sel::FLAG_RESTART_MASK`, bits 4 and 5) with the one record write `leave` makes (`restart::run`), and the next boot
//! settles it (`settle`): it reads the chip's reset status register and tells apart "the reset worked" (this boot began with a software reset) from "it did not" (this boot began with a
//! power-on reset: the restart never came back). The settle clears the bits in the boot's copy of the record; the boot's own counter write (`safe_mode::count_boot_with`) puts that on the
//! card, so a boot writes nothing extra. A boot that makes no such write (a key or one-shot safe boot, a card the runtime may not write) leaves the bits, and the next boot settles
//! them again. The note touches neither the boot counter nor safe mode, and the settings record is not written for it. A register that cannot tell the two apart is logged as unknown,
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

/// Mark the restart `reason` asks for in the selection record the card holds now: one record write (the copy that is not current, `seq + 1`). Nothing is written when there is no valid
/// record (a boot writes one) or the runtime may not write the card; the restart goes on either way. Returns the write's status.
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

/// The boot's step once it holds the record it started from: settle a restart the record marks. Logs `RESTART_SETTLED` (warn when the restart never came back, info otherwise) and clears
/// the mark in `rec`, which the boot's counter write then keeps. A boot whose record has no mark logs nothing. `seq` of the event is the record's, the one the restart wrote; `version` is
/// this boot's runtime version.
pub(crate) unsafe fn settle<P: ResetStatus>(p: &P, rec: &mut Record) {
    let reason = rec.restart_reason();
    if reason == 0 {
        return;
    }
    *rec = rec.with_restart(0);
    let rsr = p.reset_status();
    let outcome = decide(rsr);
    // a boot-start event of the same level scheme: warn (1) for a restart that did not come back, info otherwise; kept in the small ring for a test and a late debug module
    let level = if outcome == Outcome::NeverCameBack {
        logk::L_WARN << logk::LEVEL_SHIFT
    } else {
        dlog::INFO
    };
    dlog::ev(
        logk::RESTART_SETTLED,
        level | logk::F_KEEP,
        [
            outcome as u32,
            reason,
            rec.seq,
            RUNTIME_VERSION,
            rsr.map_or(u32::MAX, |r| r as u32),
        ],
    );
}

#[cfg(test)]
mod tests;
