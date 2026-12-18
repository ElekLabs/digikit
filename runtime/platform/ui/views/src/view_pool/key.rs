//! `key`: the stock walker offers a new down to a view; `call_key`: the one place a key reaches a module.

use super::ViewPool;
use crate::input_event::InputEvent;
use crate::key_default::{key_default, KeyDefault};
use crate::logical_key::LogicalKey;
use crate::slot_cookie::SlotCookie;
use crate::slot_index::SlotIndex;
use crate::view_slot::{SlotState, ViewSlot};
use dkrt_input_keys::KeyFlags;

impl ViewPool {
    /// The stock walker offers the key event of the view of `slot`. Only a new down is taken or passed here: the ups and the repeats of a key go to the receiver of its press (`route`), so every other event
    /// gives false. True when the new down is used and must not go on to the views below. An overlay passes every key on. A closing full-screen view calls no module and applies the key default alone (close-and-pass and close-and-stop do not ask for a close again). An open one
    /// gives a key with a name to the module; a key the module uses, or whose callback queued an action, is the view's. For any other key the key default decides (`key_default`): stop (taken and
    /// claimed), close and stop (NO: asked to close at once, then as stop), close and pass (the close is asked at once, the key is not claimed, so the stock screen gets press and release), or pass. A key the module used is claimed for the view; a key only stopped or taken by a closing view is claimed for nobody (`SlotCookie::nobody`), so the view hears no release of it.
    pub fn key(&self, slot: u32, code: u32, flags: KeyFlags) -> bool {
        let Some((fw, defer)) = self.link() else {
            return false;
        };
        let Some(slot) = SlotIndex::from_number(slot) else {
            return false;
        };
        let view = self.slot(slot);
        if matches!(view.state(), SlotState::Free | SlotState::Opening) || view.is_overlay() {
            return false;
        }
        // an up or a repeat belongs to the receiver of the press (core/input): this walk only decides a new down
        if !fw.key_new_down(code, flags) {
            return false;
        }
        let closing = view.state() == SlotState::Closing;
        let name = LogicalKey::of_code(code);
        // a closing view is still on the stack and covers the screen, but its module is not called any more: only the key default speaks for it
        if let (Some(key), true, false) = (name, view.is_callable(), closing) {
            let cookie = SlotCookie::new(slot, view.count()).view_cookie();
            let queued = defer.pending();
            defer.enter(code); // what the callback opens or closes waits for the release
            let returned = self.call_key(view, key, flags) != 0;
            defer.leave();
            // a press whose callback queued an action is the view's too: it takes the release the action waits for (`route`), so it reaches no view below and none that the action opens
            if returned || defer.pending() > queued {
                fw.key_claim(code, cookie);
                return true;
            }
            if view.state() != SlotState::Open {
                return false; // the callback ended the view (its owner unloaded)
            }
        }
        match key_default(name) {
            KeyDefault::Stop => {
                // taken for nobody: the module did not use the press, so it hears no release or repeat of it (<dk/platform/ui.h>)
                fw.key_claim(code, SlotCookie::nobody().view_cookie());
                true
            }
            KeyDefault::CloseStop => {
                if !closing {
                    Self::request_close(fw, view);
                }
                fw.key_claim(code, SlotCookie::nobody().view_cookie());
                true
            }
            KeyDefault::ClosePass => {
                if !closing {
                    Self::request_close(fw, view);
                }
                false
            }
            KeyDefault::Pass => false,
        }
    }

    /// A key to the module: the input callback when set (as an event), else `key`. The one place a key reaches a view, for a new down (`key`) and for an up or repeat (`route`).
    pub(super) fn call_key(&self, view: &ViewSlot, key: LogicalKey, flags: KeyFlags) -> i32 {
        let Some((fw, _)) = self.link() else {
            return 0;
        };
        let event = InputEvent::key(key.raw(), flags);
        let desc = view.desc();
        match view.input() {
            Some(input) => desc.call_input(fw, view.owner(), input, &event),
            None => desc.call_key(fw, view.owner(), key.raw(), flags.raw()),
        }
    }
}
