//! `key`: the stock walker offers a new down to a view; `call_key`: the one place a key reaches a module.

use super::ViewPool;
use crate::input_event::InputEvent;
use crate::logical_key::LogicalKey;
use crate::slot_cookie::SlotCookie;
use crate::slot_index::SlotIndex;
use crate::view_slot::{SlotState, ViewSlot};
use dkrt_input_keys::KeyFlags;

impl ViewPool {
    /// The stock walker offers the key event of the view of `slot`. Only a new down is taken or passed here: the ups and the repeats of a key go to the receiver of its press (`route`), so every other event
    /// gives false. True when the new down is used and must not go on to the views below. An overlay passes every key on. A full-screen view takes every new down that it does not pass on itself: a key
    /// without a logical name, a view without `key` or `input`, or one that is closing, is taken without a call, so no key acts on the stock screen that the view covers. A taken key is claimed for the view.
    pub fn key(&self, slot: u32, code: u32, flags: KeyFlags) -> bool {
        let Some((fw, defer)) = self.link() else {
            return false;
        };
        let Some(slot) = SlotIndex::from_number(slot) else {
            return false;
        };
        let view = self.slot(slot);
        if matches!(view.state(), SlotState::Free | SlotState::Opening) || view.is_overlay()
        {
            return false;
        }
        // an up or a repeat belongs to the receiver of the press (core/input): this walk only decides a new down
        if !fw.key_new_down(code, flags) {
            return false;
        }
        let cookie = SlotCookie::new(slot, view.count()).view_cookie();
        let name = LogicalKey::of_code(code);
        let callable =
            view.state() != SlotState::Closing && view.is_callable();
        let key = match name {
            Some(key) if callable => key,
            _ => {
                // a full-screen view covers the screen: a key it cannot name must not act on the stock screen below
                fw.key_claim(code, cookie);
                return true;
            }
        };
        let queued = defer.pending();
        defer.enter(code); // what the callback opens or closes waits for the release
        let used = self.call_key(view, key, flags) != 0;
        defer.leave();
        // a used key is this view's. So is one whose press queued an action, used or not: the view takes the release the action waits for (`route`), so it reaches no view below and none that the action opens
        if used || defer.pending() > queued {
            fw.key_claim(code, cookie);
        }
        used
    }

    /// A key to the module: the input callback when set (as an event), else `key`. The one place a key reaches a view, for a new down (`key`) and for an up or repeat (`route`).
    pub(super) fn call_key(&self, view: &ViewSlot, key: LogicalKey, flags: KeyFlags) -> i32 {
        let event = InputEvent::key(key.raw(), flags.is_press());
        let desc = view.desc();
        match view.input() {
            Some(input) => desc.call_input(input, &event),
            None => desc.call_key(key.raw(), flags.raw()),
        }
    }
}
