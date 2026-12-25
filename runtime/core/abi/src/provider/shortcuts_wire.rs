//! The wire of the shortcuts service's query and command parts (docs/plans/shortcuts.md 9.2): the operation numbers, the layout of a listed action and of the capture report, and the readers
//! of both. The service writes these bytes (`services/shortcuts`), a resident page reads them; both name the offsets here, so the format has one owner. The `Q_LIST` envelope (paging, items)
//! is [`query_list`](super::query_list); this file is the body of one item.
//!
//! A listed action (`Q_LIST`, kind [`LIST_KIND_ACTION`]) has the item key `hold << 8 | first press key` (0 for an action no keys are bound to) and, as consumer, the module record + 1 that
//! declares it. Its body is big-endian: the action id hash, the label (NUL padded), the hash of the page the action is for (0: global), the binding's hold key, first press key and press count
//! (all 0 for an unbound action), the flags, the action kind, the binding that keeps the keys when this one is clashed (its owner and action; 0 when none), and the layer that decided the keys
//! (`dkrt_abi::binding::layer`).
//!
//! The revision (`Q_REVISION`) is a u32, big-endian: it moves when the list `Q_LIST` gives may have changed, so a page reads the list again only then. It is the core's bindings revision as the service last read it (0 before
//! its first read), never a count of the service's own: a reload of the service's file takes its consumers down and up again, so the number cannot repeat across instances.
//!
//! The capture report (`Q_CAPTURE`) is 24 bytes, big-endian: the phase, the module and the action id hash the capture is for, the chord's hold key, first press key and press count (all 0 unless
//! the phase is `Captured`), the flags, and the binding that has the chord's keys already (its owner and action; 0 when none), and the chord as the source of a key binding (what a saved change keeps).
use dkrt_sdk::shortcuts::ACTION_LABEL_BYTES;

use super::query_list::{ListItem, Q_OWN};

/// The actions the service lists and a page holds, all modules together: the loader refuses a module past it (`[limits.max] shortcut_actions` of sdk/decl).
pub const MAX_ACTIONS: usize = dkrt_sdk::limits::SHORTCUT_ACTIONS;

/// The operation that reports the capture: where it stands and the chord it took.
pub const Q_CAPTURE: u32 = Q_OWN;
/// The operation that reports the revision of the list (no request, reply [`REVISION_REPLY_BYTES`]).
pub const Q_REVISION: u32 = Q_OWN + 1;
/// Bytes of the reply of `Q_REVISION`.
pub const REVISION_REPLY_BYTES: usize = 4;
/// Command: take the next chord for an action (request [`CAPTURE_NEXT_REQUEST_BYTES`]).
pub const C_CAPTURE_NEXT: u32 = Q_OWN;
/// Command: end the capture (no request).
pub const C_CANCEL_CAPTURE: u32 = Q_OWN + 1;
/// Command: read the core's binding list again now, so that the next `Q_REVISION` and `Q_LIST` hold a change the page just saved (no request).
pub const C_REFRESH: u32 = Q_OWN + 2;
/// Bytes of the request of `C_CAPTURE_NEXT`: `[owner u8, 3 reserved, action u32 BE]`.
pub const CAPTURE_NEXT_REQUEST_BYTES: usize = 8;

/// The kind of the items `Q_LIST` gives: an action. It replaced the binding kind (1) of runtime 0.20.1; a reader of the old format asks for kind 1 and gets nothing.
pub const LIST_KIND_ACTION: u16 = 2;

pub const ACTION_ID: usize = 0;
pub const ACTION_LABEL: usize = 4;
pub const ACTION_SCOPE: usize = ACTION_LABEL + ACTION_LABEL_BYTES;
pub const HOLD: usize = ACTION_SCOPE + 4;
pub const PRESS_FIRST: usize = HOLD + 2;
pub const PRESS_COUNT: usize = PRESS_FIRST + 2;
pub const FLAGS: usize = PRESS_COUNT + 1;
pub const ACTION_KIND: usize = FLAGS + 1;
pub const KEEPER_OWNER: usize = ACTION_KIND + 1;
pub const KEEPER_ACTION: usize = KEEPER_OWNER + 1;
pub const LAYER: usize = KEEPER_ACTION + 4;
/// Bytes of the body of one listed action.
pub const BODY_BYTES: usize = LAYER + 1;

/// Flag: a binding of a page takes keys of a live global binding and wins them while its page is on top.
pub const FLAG_SHADOWS: u8 = 1;
/// Flag: keys are bound to the action (the binding fields are set).
pub const FLAG_BOUND: u8 = 2;
/// Flag: another binding keeps the keys of this one; it does nothing until that one is gone (the keeper is in the body).
pub const FLAG_CLASHED: u8 = 4;
/// Flag: a key of the binding has no panel code on this device.
pub const FLAG_INACTIVE: u8 = 8;
/// Flag: a binding of the action does not fit the shortcuts' table (more bindings than they hold, after a module came): it does nothing until one goes.
pub const FLAG_NO_ROOM: u8 = 16;

pub const CAPTURE_PHASE: usize = 0;
pub const CAPTURE_OWNER: usize = 1;
pub const CAPTURE_TARGET_ACTION: usize = 4;
pub const CAPTURE_HOLD: usize = 8;
pub const CAPTURE_PRESS_FIRST: usize = 10;
pub const CAPTURE_PRESS_COUNT: usize = 12;
pub const CAPTURE_FLAGS: usize = 13;
pub const CAPTURE_CLASH_OWNER: usize = 14;
pub const CAPTURE_CLASHED_ACTION: usize = 16;
pub const CAPTURE_SOURCE: usize = 20;
/// Bytes of the capture report.
pub const CAPTURE_REPLY_BYTES: usize = CAPTURE_SOURCE + 4;

/// Capture flag: a key of the chord has no panel code on this device.
pub const CAPTURE_FLAG_INACTIVE: u8 = 1;

/// The phase of a capture in [`CaptureReport::phase`].
pub mod phase {
    pub const IDLE: u8 = 0;
    pub const WAITING: u8 = 1;
    pub const CAPTURED: u8 = 2;
    pub const CANCELLED: u8 = 3;
}

fn half(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b[at], b[at + 1]])
}

fn word(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// One listed action, read from an item of `Q_LIST`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListedAction<'a> {
    /// The module record + 1 that declares the action.
    pub consumer: u8,
    pub id: u32,
    /// The label without its NUL padding.
    pub label: &'a [u8],
    pub scope: u32,
    pub hold: u16,
    pub press_first: u16,
    pub press_count: u8,
    pub flags: u8,
    pub kind: u8,
    /// The binding that keeps this one's keys: its owner (module record + 1) and action id hash.
    pub keeper: Option<(u8, u32)>,
    /// The layer that decided the keys (`dkrt_abi::binding::layer`).
    pub layer: u8,
}

impl<'a> ListedAction<'a> {
    /// The action in `item`. `None` for an item of another kind or a body shorter than [`BODY_BYTES`].
    pub fn read(item: &ListItem<'a>) -> Option<ListedAction<'a>> {
        if item.kind != LIST_KIND_ACTION {
            return None;
        }
        let b = item.body.get(..BODY_BYTES)?;
        let label = &b[ACTION_LABEL..ACTION_SCOPE];
        let end = label.iter().position(|&c| c == 0).unwrap_or(label.len());
        Some(ListedAction {
            consumer: item.consumer,
            id: word(b, ACTION_ID),
            label: &label[..end],
            scope: word(b, ACTION_SCOPE),
            hold: half(b, HOLD),
            press_first: half(b, PRESS_FIRST),
            press_count: b[PRESS_COUNT],
            flags: b[FLAGS],
            kind: b[ACTION_KIND],
            keeper: (b[KEEPER_OWNER] != 0).then(|| (b[KEEPER_OWNER], word(b, KEEPER_ACTION))),
            layer: b[LAYER],
        })
    }

    pub fn bound(&self) -> bool {
        self.flags & FLAG_BOUND != 0
    }

    pub fn clashed(&self) -> bool {
        self.flags & FLAG_CLASHED != 0
    }
}

/// The capture report of `Q_CAPTURE`, read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureReport {
    pub phase: u8,
    pub owner: u8,
    pub action: u32,
    pub hold: u16,
    pub press_first: u16,
    pub press_count: u8,
    pub inactive: bool,
    /// The binding that has the chord's keys already: its owner and action id hash.
    pub clash: Option<(u8, u32)>,
    /// The chord as a key binding's source.
    pub source: [u8; 4],
}

impl CaptureReport {
    /// The report in `bytes`. `None` for fewer bytes than the report has.
    pub fn read(bytes: &[u8]) -> Option<CaptureReport> {
        let b = bytes.get(..CAPTURE_REPLY_BYTES)?;
        let clash_owner = b[CAPTURE_CLASH_OWNER];
        Some(CaptureReport {
            phase: b[CAPTURE_PHASE],
            owner: b[CAPTURE_OWNER],
            action: word(b, CAPTURE_TARGET_ACTION),
            hold: half(b, CAPTURE_HOLD),
            press_first: half(b, CAPTURE_PRESS_FIRST),
            press_count: b[CAPTURE_PRESS_COUNT],
            inactive: b[CAPTURE_FLAGS] & CAPTURE_FLAG_INACTIVE != 0,
            clash: (clash_owner != 0).then(|| (clash_owner, word(b, CAPTURE_CLASHED_ACTION))),
            source: word(b, CAPTURE_SOURCE).to_be_bytes(),
        })
    }
}
