//! `Q_LIST`: every action of every loaded module, in the order the modules registered them, with the keys it has and what is wrong with them.
//!
//! An item is one action: its key is the hold key and the first press key (`hold << 8 | first`, 0 for an action no keys are bound to), its kind `LIST_KIND_ACTION`, its consumer the module record + 1
//! that declares it. The body is big-endian (offsets below): the action's id hash, its label, the hash of the page it is for (0: global), the binding's hold key and first press key and the press count
//! (a group has more than one; all 0 for an unbound action), the flags, the action kind, and the binding that keeps the keys when this one is `clashed` (its owner and action; 0 when none).
//!
//! The kind is the version of the format: `LIST_KIND_ACTION` replaced the binding kind (1) of runtime 0.20.1, which listed only the bound actions. A reader of the old format asks for kind 1 and is refused (`E_CONTRACT`), not given an empty list; so is any kind that is neither `ANY_KIND` nor `LIST_KIND_ACTION`.
use crate::actions::Action;
use crate::bindings::{Binding, LABEL_BYTES};
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::provider::query_list::{ListItem, ListReply, ListRequest, ANY_KIND};
use dkrt_abi::provider::Status;
use dkrt_sdk::shortcuts::ACTION_LABEL_BYTES;
use dkrt_sdk::E_CONTRACT;

/// The kind of the items `Q_LIST` gives: an action.
pub const LIST_KIND_ACTION: u16 = 2;

pub const ACTION_ID: usize = 0;
pub const ACTION_LABEL: usize = 4;
pub const ACTION_SCOPE: usize = ACTION_LABEL + LABEL_BYTES;
pub const HOLD: usize = ACTION_SCOPE + 4;
pub const PRESS_FIRST: usize = HOLD + 2;
pub const PRESS_COUNT: usize = PRESS_FIRST + 2;
pub const FLAGS: usize = PRESS_COUNT + 1;
pub const ACTION_KIND: usize = FLAGS + 1;
pub const KEEPER_OWNER: usize = ACTION_KIND + 1;
pub const KEEPER_ACTION: usize = KEEPER_OWNER + 1;
/// Bytes of the body of one listed action.
pub const BODY_BYTES: usize = KEEPER_ACTION + 4;

/// Flag: a binding of a page takes keys of a live global binding and wins them while its page is on top.
pub const FLAG_SHADOWS: u8 = 1;
/// Flag: keys are bound to the action (the binding fields are set).
pub const FLAG_BOUND: u8 = 2;
/// Flag: another binding keeps the keys of this one; it does nothing until that one is gone (the keeper is in the body).
pub const FLAG_CLASHED: u8 = 4;
/// Flag: a key of the binding has no panel code on this device.
pub const FLAG_INACTIVE: u8 = 8;

const _: () = assert!(ACTION_LABEL_BYTES == LABEL_BYTES);

/// One listed action: its item key and consumer and its body.
#[derive(Clone, Copy)]
struct Row {
    key: u32,
    consumer: u8,
    body: [u8; BODY_BYTES],
}

impl Row {
    fn of<R: KeyRoutine>(s: &Shortcuts<R>, action: &Action) -> Row {
        let mut body = [0u8; BODY_BYTES];
        body[ACTION_ID..ACTION_LABEL].copy_from_slice(&action.id().to_be_bytes());
        body[ACTION_LABEL..ACTION_SCOPE].copy_from_slice(&action.label());
        body[ACTION_SCOPE..HOLD].copy_from_slice(&action.scope().to_be_bytes());
        body[ACTION_KIND] = action.kind() as u8;
        let mut key = 0;
        if let Some((index, b)) = s.bindings().of_action(action.owner(), action.id()) {
            key = u32::from(b.keys.hold()) << 8 | u32::from(b.keys.press().first());
            body[HOLD..PRESS_FIRST].copy_from_slice(&u16::from(b.keys.hold()).to_be_bytes());
            body[PRESS_FIRST..PRESS_COUNT]
                .copy_from_slice(&u16::from(b.keys.press().first()).to_be_bytes());
            body[PRESS_COUNT] = b.keys.press().count();
            body[FLAGS] = flags(s, index, b);
            if let Some(keeper) = s.bindings().keeper_of(index) {
                body[KEEPER_OWNER] = keeper.owner;
                body[KEEPER_ACTION..BODY_BYTES].copy_from_slice(&keeper.action.to_be_bytes());
            }
        }
        Row {
            key,
            consumer: action.owner(),
            body,
        }
    }
}

fn flags<R: KeyRoutine>(s: &Shortcuts<R>, index: usize, b: &Binding) -> u8 {
    FLAG_BOUND
        | if b.clashed { FLAG_CLASHED } else { 0 }
        | if b.inactive { FLAG_INACTIVE } else { 0 }
        | if s.bindings().shadows_global(index) {
            FLAG_SHADOWS
        } else {
            0
        }
}

/// The reply of `Q_LIST` for the request `req`, written to `reply`: its length.
pub(super) fn list<R: KeyRoutine>(
    s: &Shortcuts<R>,
    req: &[u8],
    reply: &mut [u8],
) -> Result<usize, Status> {
    let req = ListRequest::parse(req)?;
    if req.kind != ANY_KIND && req.kind != LIST_KIND_ACTION {
        return Err(E_CONTRACT);
    }
    let mut rows = [Row {
        key: 0,
        consumer: 0,
        body: [0; BODY_BYTES],
    }; crate::actions::MAX_ACTIONS];
    let mut n = 0;
    for action in s.actions().iter() {
        rows[n] = Row::of(s, action);
        n += 1;
    }
    let items = rows[..n].iter().map(|r| ListItem {
        key: r.key,
        kind: LIST_KIND_ACTION,
        consumer: r.consumer,
        body: &r.body,
    });
    ListReply::new(reply)?.fill(&req, items)
}
