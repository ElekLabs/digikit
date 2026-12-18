//! The restart note: what a software restart leaves in the settings record before the reset, and how the next boot settles it.
//!
//! A restart that never came back (a frozen picture, then a black screen: the 2026-12 Syntakt report) leaves nothing a later boot can read: the log and the crash record live in RAM.
//! So the core writes the settings key `dk/restart` before every `dkrt_restart` (`restart::run`; the settings record is the store that already holds `dk/fault`, so there is no second record
//! format, and a runtime that does not know the key keeps it like any other entry), and the next boot settles it (`settle`): it reads the chip's reset status register and tells apart
//! "the reset worked" (this boot began with a software reset) from "it did not" (this boot began with a power-on reset: the restart never came back). The settle removes the key. It touches
//! neither the boot counter nor safe mode. A register that cannot tell the two apart is logged as unknown, never guessed.
//!
//! The crash handler's resets are not noted: `fault::store_fault` already writes the fault record (`dk/fault`) before it resets, and the next boot reads it.

use crate::{dlog, settings};
use dkrt_sdk::*;

/// The settings key of the note.
pub(crate) const KEY: &[u8] = b"dk/restart";
const MAGIC: u32 = 0x5253_5431; // "RST1"
/// The note's size: magic, reason, seq and version, big-endian words.
pub(crate) const BYTES: usize = 16;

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

/// What a restart left: who asked, the selection record's seq at that boot and the runtime version of that boot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Note {
    pub reason: u32,
    pub seq: u32,
    pub version: u32,
}

impl Note {
    pub(crate) fn encode(&self) -> [u8; BYTES] {
        let mut b = [0u8; BYTES];
        b[0..4].copy_from_slice(&MAGIC.to_be_bytes());
        b[4..8].copy_from_slice(&self.reason.to_be_bytes());
        b[8..12].copy_from_slice(&self.seq.to_be_bytes());
        b[12..16].copy_from_slice(&self.version.to_be_bytes());
        b
    }

    /// The note in `b`; `None` for a value of another size or magic.
    pub(crate) fn decode(b: &[u8]) -> Option<Note> {
        if b.len() != BYTES {
            return None;
        }
        let w = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        if w(0) != MAGIC {
            return None;
        }
        Some(Note {
            reason: w(4),
            seq: w(8),
            version: w(12),
        })
    }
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

/// Leave the note for a restart `reason` asks for: into the RAM record, which the restart then writes (`restart::run`). The result of `settings::put` (the restart goes on whatever it is).
pub(crate) unsafe fn leave(reason: u32) -> i32 {
    let note = Note {
        reason,
        seq: crate::boot::info().seq,
        version: RUNTIME_VERSION,
    };
    settings::put(KEY, &note.encode())
}

/// Take the note back out of the RAM record: a restart that was refused after `leave` (idempotent: no note, no change).
pub(crate) unsafe fn withdraw() -> i32 {
    settings::remove(KEY)
}

/// The boot's step after the settings are loaded: settle a note a restart left. Logs `RESTART_SETTLED` (warn when the restart never came back, info otherwise) and removes the key. A boot
/// that finds no note (a cold start, an older runtime's restart) logs nothing. A note that does not decode is removed with no event.
pub(crate) unsafe fn settle<P: ResetStatus>(p: &P) {
    let mut v = [0u8; BYTES + 1];
    let n = settings::get(KEY, &mut v);
    if n < 0 {
        return; // no note (or the store is off, or the value is longer than a note: the key stays for whoever wrote it)
    }
    let found = Note::decode(&v[..n as usize]);
    // removed and written now: a boot that dies before the settings' 2 s delay would settle the same note again
    settings::remove(KEY);
    settings::flush_if_dirty();
    let Some(note) = found else { return };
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
            note.reason,
            note.seq,
            note.version,
            rsr.map_or(u32::MAX, |r| r as u32),
        ],
    );
}

#[cfg(test)]
mod tests;
