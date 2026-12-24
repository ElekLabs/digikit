//! `Q_LIST`: every action of every loaded module, in module load order, with the keys it has and what is wrong with them. The actions are the core's (`CoreApi::actions`); the keys are the service's table.
//!
//! An item is one action: its key is the hold key and the first press key (`hold << 8 | first`, 0 for an action no keys are bound to), its kind `LIST_KIND_ACTION`, its consumer the module record + 1
//! that declares it. At most `MAX_ACTIONS` are listed. The body is big-endian (offsets below): the action's id hash, its label, the hash of the page it is for (0: global), the binding's hold key and first press key and the press count
//! (a group has more than one; all 0 for an unbound action), the flags, the action kind, and the binding that keeps the keys when this one is `clashed` (its owner and action; 0 when none).
//!
//! The layout is `dkrt_abi::provider::shortcuts_wire` (the service writes it, a page reads it). The kind is the version of the format: `LIST_KIND_ACTION` replaced the binding kind (1) of runtime 0.20.1, which listed only the bound actions. A reader of the old format asks for kind 1 and is refused (`E_CONTRACT`), not given an empty list; so is any kind that is neither `ANY_KIND` nor `LIST_KIND_ACTION`.
use crate::bindings::{Binding, MAX_BINDINGS};
use crate::core_lists::{actions, key_bindings};
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::binding::ActionRow;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::query_list::{ListItem, ListReply, ListRequest, ANY_KIND};
use dkrt_abi::provider::shortcuts_wire::MAX_ACTIONS;
use dkrt_abi::provider::Status;
use dkrt_sdk::shortcuts::action_kind;
use dkrt_sdk::E_CONTRACT;

pub use dkrt_abi::provider::shortcuts_wire::{
    ACTION_ID, ACTION_KIND, ACTION_LABEL, ACTION_SCOPE, BODY_BYTES, FLAGS, FLAG_BOUND,
    FLAG_CLASHED, FLAG_INACTIVE, FLAG_SHADOWS, FLAG_UNFITTED, HOLD, KEEPER_ACTION, KEEPER_OWNER,
    LIST_KIND_ACTION, PRESS_COUNT, PRESS_FIRST,
};

/// One listed action: its item key and consumer and its body.
#[derive(Clone, Copy)]
struct Row {
    key: u32,
    consumer: u8,
    body: [u8; BODY_BYTES],
}

impl Row {
    fn of<C: CoreApi, R: KeyRoutine>(core: &C, s: &Shortcuts<R>, action: &ActionRow) -> Row {
        let (owner, id) = (action.owner.id(), action.target.item.0);
        let mut body = [0u8; BODY_BYTES];
        body[ACTION_ID..ACTION_LABEL].copy_from_slice(&id.to_be_bytes());
        body[ACTION_LABEL..ACTION_SCOPE].copy_from_slice(&action.label);
        body[ACTION_SCOPE..HOLD].copy_from_slice(&action.scope.to_be_bytes());
        body[ACTION_KIND] = action_kind::TRIGGER as u8;
        let mut key = 0;
        if let Some((index, b)) = s.bindings().of_action(owner, id) {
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
        } else if s.bindings().count() == MAX_BINDINGS
            && key_bindings(core, 0).any(|row| row.target == action.target)
        {
            body[FLAGS] = FLAG_UNFITTED;
        }
        Row {
            key,
            consumer: owner,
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
pub(super) fn list<C: CoreApi, R: KeyRoutine>(
    core: &C,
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
    }; MAX_ACTIONS];
    let mut n = 0;
    for (slot, action) in rows.iter_mut().zip(actions(core, 0)) {
        *slot = Row::of(core, s, &action);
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
