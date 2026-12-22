//! `Q_CAPTURE`: where the capture stands and the chord it took, read when asked (the checks are made on the bindings as they are now, not when the chord was pressed).
//!
//! The reply is 20 bytes, big-endian (offsets below): the phase (`CapturePhase`), the module and the action id hash the capture is for, the chord's hold key and first press key and press count
//! (all 0 unless the phase is `Captured`), the flags, and the binding that has the chord's keys already (its owner and action; 0 when none).
//!
//! Stock combinations of the firmware are not checked here: the card has no table of them. The page marks them from the table generated into the system package (docs/plans/shortcuts.md 9.2, b.3).
use crate::bindings::Clash;
use crate::chords::CapturePhase;
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::provider::Status;
use dkrt_sdk::E_TOO_BIG;

pub const CAPTURE_PHASE: usize = 0;
pub const CAPTURE_OWNER: usize = 1;
pub const CAPTURE_TARGET_ACTION: usize = 4;
pub const CAPTURE_HOLD: usize = 8;
pub const CAPTURE_PRESS_FIRST: usize = 10;
pub const CAPTURE_PRESS_COUNT: usize = 12;
pub const CAPTURE_FLAGS: usize = 13;
pub const CAPTURE_CLASH_OWNER: usize = 14;
pub const CAPTURE_CLASHED_ACTION: usize = 16;
/// Bytes of the reply.
pub const CAPTURE_REPLY_BYTES: usize = 20;

/// Flag: a key of the chord has no panel code on this device.
pub const CAPTURE_FLAG_INACTIVE: u8 = 1;

/// The reply of `Q_CAPTURE`, read: the typed form of the bytes.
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
}

impl CaptureReply {
    /// The reply in `bytes`. `None` for fewer bytes than the reply has.
    pub fn parse(bytes: &[u8]) -> Option<CaptureReply> {
        let b = bytes.get(..CAPTURE_REPLY_BYTES)?;
        let word = |at: usize| u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
        let half = |at: usize| u16::from_be_bytes([b[at], b[at + 1]]);
        let clash_owner = b[CAPTURE_CLASH_OWNER];
        Some(CaptureReply {
            phase: b[CAPTURE_PHASE],
            owner: b[CAPTURE_OWNER],
            action: word(CAPTURE_TARGET_ACTION),
            hold: half(CAPTURE_HOLD),
            press_first: half(CAPTURE_PRESS_FIRST),
            press_count: b[CAPTURE_PRESS_COUNT],
            inactive: b[CAPTURE_FLAGS] & CAPTURE_FLAG_INACTIVE != 0,
            clash: (clash_owner != 0).then(|| Clash {
                owner: clash_owner,
                action: word(CAPTURE_CLASHED_ACTION),
            }),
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
    let capture = s.chords().capture();
    out[CAPTURE_PHASE] = capture.phase() as u8;
    if let Some(target) = capture.target() {
        out[CAPTURE_OWNER] = target.owner;
        out[CAPTURE_TARGET_ACTION..CAPTURE_HOLD].copy_from_slice(&target.action.to_be_bytes());
    }
    if let (CapturePhase::Captured, Some(keys), Some(target)) =
        (capture.phase(), capture.keys(), capture.target())
    {
        out[CAPTURE_HOLD..CAPTURE_PRESS_FIRST]
            .copy_from_slice(&u16::from(keys.hold()).to_be_bytes());
        out[CAPTURE_PRESS_FIRST..CAPTURE_PRESS_COUNT]
            .copy_from_slice(&u16::from(keys.press().first()).to_be_bytes());
        out[CAPTURE_PRESS_COUNT] = keys.press().count();
        let scope = s
            .actions()
            .find(target.owner, target.action)
            .map_or(0, |a| a.scope());
        let profile = DeviceProfile::by_id(core.device_id());
        let check = s
            .bindings()
            .check(profile.as_ref(), keys, target.owner, target.action, scope);
        out[CAPTURE_FLAGS] = if check.inactive {
            CAPTURE_FLAG_INACTIVE
        } else {
            0
        };
        if let Some(clash) = check.clash {
            out[CAPTURE_CLASH_OWNER] = clash.owner;
            out[CAPTURE_CLASHED_ACTION..CAPTURE_REPLY_BYTES]
                .copy_from_slice(&clash.action.to_be_bytes());
        }
    }
    Ok(CAPTURE_REPLY_BYTES)
}
