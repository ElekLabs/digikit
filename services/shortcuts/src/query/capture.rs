//! `Q_CAPTURE`: where the capture stands and the chord it took, read when asked (the checks are made on the bindings as they are now, not when the chord was pressed).
//!
//! The reply is 24 bytes, big-endian (offsets in `dkrt_abi::provider::shortcuts_wire`): the phase (`CapturePhase`), the module and the action id hash the capture is for, the chord's hold key and first press key and press count
//! (all 0 unless the phase is `Captured`), the flags, and the binding that has the chord's keys already (its owner and action; 0 when none), and the chord as a key binding's source (a range of keys is named by its key group).
//!
//! Stock combinations of the firmware are not checked here: the card has no table of them. The page marks them from the table generated into the system package (docs/plans/shortcuts.md 9.2, b.3).
use crate::bindings::Clash;
use crate::capture_now::CaptureNow;
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;
use dkrt_sdk::E_TOO_BIG;

use dkrt_abi::provider::shortcuts_wire::CaptureReport;
pub use dkrt_abi::provider::shortcuts_wire::{
    CAPTURE_CLASHED_ACTION, CAPTURE_CLASH_OWNER, CAPTURE_FLAGS, CAPTURE_FLAG_INACTIVE,
    CAPTURE_HOLD, CAPTURE_OWNER, CAPTURE_PHASE, CAPTURE_PRESS_COUNT, CAPTURE_PRESS_FIRST,
    CAPTURE_REPLY_BYTES, CAPTURE_SOURCE, CAPTURE_TARGET_ACTION,
};

/// The reply of `Q_CAPTURE`, read: the typed form of the bytes (the reader is `dkrt_abi::provider::shortcuts_wire`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CaptureReply {
    pub phase: u8,
    pub owner: u8,
    pub action: u32,
    pub hold: u16,
    pub press_first: u16,
    pub press_count: u8,
    pub inactive: bool,
    pub clash: Option<Clash>,
    pub source: [u8; 4],
}

impl CaptureReply {
    /// The reply in `bytes`. `None` for fewer bytes than the reply has.
    pub fn parse(bytes: &[u8]) -> Option<CaptureReply> {
        let r = CaptureReport::read(bytes)?;
        Some(CaptureReply {
            phase: r.phase,
            owner: r.owner,
            action: r.action,
            hold: r.hold,
            press_first: r.press_first,
            press_count: r.press_count,
            inactive: r.inactive,
            clash: r.clash.map(|(owner, action)| Clash { owner, action }),
            source: r.source,
        })
    }
}

pub(super) fn report<C: CoreApi, R: KeyRoutine>(
    s: &Shortcuts<R>,
    core: &C,
    reply: &mut [u8],
) -> Result<usize, Status> {
    let out = reply.get_mut(..CAPTURE_REPLY_BYTES).ok_or(E_TOO_BIG)?;
    out.fill(0);
    let now = CaptureNow::of(core, s);
    out[CAPTURE_PHASE] = now.phase as u8;
    out[CAPTURE_OWNER] = now.owner;
    out[CAPTURE_TARGET_ACTION..CAPTURE_HOLD].copy_from_slice(&now.action.to_be_bytes());
    if let Some(chord) = now.chord {
        out[CAPTURE_HOLD..CAPTURE_PRESS_FIRST]
            .copy_from_slice(&u16::from(chord.keys.hold()).to_be_bytes());
        out[CAPTURE_PRESS_FIRST..CAPTURE_PRESS_COUNT]
            .copy_from_slice(&u16::from(chord.keys.press().first()).to_be_bytes());
        out[CAPTURE_PRESS_COUNT] = chord.keys.press().count();
        out[CAPTURE_FLAGS] = if chord.check.inactive {
            CAPTURE_FLAG_INACTIVE
        } else {
            0
        };
        if let Some(clash) = chord.check.clash {
            out[CAPTURE_CLASH_OWNER] = clash.owner;
            out[CAPTURE_CLASHED_ACTION..CAPTURE_SOURCE]
                .copy_from_slice(&clash.action.to_be_bytes());
        }
        out[CAPTURE_SOURCE..CAPTURE_REPLY_BYTES].copy_from_slice(&chord.source);
    }
    Ok(CAPTURE_REPLY_BYTES)
}
