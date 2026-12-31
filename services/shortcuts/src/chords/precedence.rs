//! `Precedence`: which shortcut may fire at one press, and in which order (docs/plans/shortcuts.md 8.8c). The one rule, in the one place: a modal page, then the focused control's own chords, then the
//! page's shortcuts, then the global ones. Modules only declare scopes and controls only declare chords as data; neither encodes this order, so changing it is an edit here.
use crate::page::TopPage;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::platform::DeviceProfile;
use dkrt_sdk::input::{
    INPUT_FLAG_DOUBLE, INPUT_FLAG_DOWN, INPUT_FLAG_FUNC, INPUT_FLAG_HOLD, INPUT_FLAG_LONG_HOLD,
    INPUT_FLAG_REPEAT, INPUT_FLAG_TAP, INPUT_KEY,
};
use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::keys::{NO, YES};

/// The bits of a key event's flags word that a chord names (the `DK_INPUT_FLAG_*` of `<dk/platform/input_event.h>`, the same on every device).
const EVENT_BITS: u32 = INPUT_FLAG_DOWN
    | INPUT_FLAG_FUNC
    | INPUT_FLAG_DOUBLE
    | INPUT_FLAG_REPEAT
    | INPUT_FLAG_TAP
    | INPUT_FLAG_HOLD
    | INPUT_FLAG_LONG_HOLD;

/// The layout of a `dk_chord` (`<dk/platform/ui.h>`): five words.
const CHORD_BYTES: u32 = 20;
const CHORD_KIND: u32 = 0;
const CHORD_CONTROL: u32 = 4;
const CHORD_GROUP: u32 = 8;
const CHORD_SET: u32 = 12;
const CHORD_CLEAR: u32 = 16;

/// Which tier of the order a binding is in at this press. A binding that is in none does not fire.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier {
    /// A binding that is for the page on top.
    Page,
    /// A global binding.
    Global,
}

/// What stands above the shortcuts at one press. A plain value: the chords of the focused control were read when it was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Precedence {
    /// The page on top: its owner and scope. None: a stock view is on top, or the page is not callable.
    page: Option<(u8, u32)>,
    /// No shortcut fires: the page is modal, or its focused control has a chord for this press.
    silent: bool,
    /// A question of the firmware is on top: YES and NO are its.
    question: bool,
}

impl Precedence {
    /// The tiers in the order they are tried.
    pub const ORDER: [Tier; 2] = [Tier::Page, Tier::Global];

    /// No module page is on top: the global bindings alone.
    pub const fn global_only() -> Precedence {
        Precedence {
            page: None,
            silent: false,
            question: false,
        }
    }

    /// The precedence of a press of the logical key `key` with the event's flags word `flags`, over the page `page` (`None`: none is on top). The chords of the page's focused control are read from
    /// the module's memory through `core`.
    pub fn at_press<C: CoreApi>(
        core: &C,
        profile: &DeviceProfile,
        page: Option<TopPage>,
        key: u32,
        flags: u32,
    ) -> Precedence {
        let Some(page) = page else {
            return Precedence::global_only();
        };
        if page.question() {
            return Precedence {
                question: true,
                ..Precedence::global_only()
            };
        }
        let silent =
            page.modal() || Self::chord_takes(core, profile, &page, key, flags & EVENT_BITS);
        Precedence {
            page: Some((page.owner(), page.scope())),
            silent,
            question: false,
        }
    }

    /// Whether a binding with `keys` may not fire for them: while the firmware asks a question, none that holds or presses YES or NO.
    pub fn keeps(&self, keys: &KeyPair) -> bool {
        self.question
            && [YES, NO]
                .iter()
                .any(|&k| u32::from(keys.hold()) == k || keys.press().contains(k).is_some())
    }

    /// Whether no shortcut may fire.
    pub const fn is_silent(&self) -> bool {
        self.silent
    }

    /// The tier of a binding of `owner` with `scope` (0: global) at this press, or `None` when it may not fire: a binding that is for a page fires only while that page is on top.
    pub fn tier(&self, owner: u8, scope: u32) -> Option<Tier> {
        if scope == 0 {
            return Some(Tier::Global);
        }
        (self.page == Some((owner, scope))).then_some(Tier::Page)
    }

    /// Whether a chord of the page's focused control is this press: a key chord (or a chord of the key group that holds its key) whose set bits are all in `bits` and whose clear bits are all out of it.
    fn chord_takes<C: CoreApi>(
        core: &C,
        profile: &DeviceProfile,
        page: &TopPage,
        key: u32,
        bits: u32,
    ) -> bool {
        let (first, count) = page.chords();
        if first == 0 {
            return false;
        }
        (0..count).any(|i| {
            let at = first + i * CHORD_BYTES;
            // SAFETY: core/ui kept the list the module gave (`dk_ui_view_set_chords`: static module memory, even address, at most 64 chords) and answered with it for the page that is on top now.
            let word = |field: u32| unsafe { core.rd(at + field) };
            word(CHORD_KIND) == INPUT_KEY
                && Self::names_key(profile, word(CHORD_CONTROL), word(CHORD_GROUP) != 0, key)
                && bits & word(CHORD_SET) == word(CHORD_SET)
                && bits & word(CHORD_CLEAR) == 0
        })
    }

    /// Whether a chord's `control` names `key`: exactly, or (a group chord) any key of the key group on this device that holds `control`.
    fn names_key(profile: &DeviceProfile, control: u32, group: bool, key: u32) -> bool {
        if !group {
            return control == key;
        }
        profile.key_groups.iter().any(|g| {
            let holds =
                |k: u32| k >= u32::from(g.first) && k < u32::from(g.first) + u32::from(g.count);
            holds(control) && holds(key)
        })
    }
}
