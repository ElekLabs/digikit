//! KeyCapture: the owner of "who receives each key's up".

use crate::counters::Counters;
use crate::disposition::Disposition;
use crate::firmware_key::{FirmwareKey, KEYS};
use crate::key_flags::KeyFlags;
use crate::panel_code::PanelCode;
use crate::receiver::Receiver;
use crate::route::{Route, RouteFn};
use crate::slot_set::SlotSet;
use crate::subscriber_slot::SubscriberSlot;
use crate::view_cookie::ViewCookie;
use core::cell::Cell;

/// One entry per firmware key index (the `KeyEvent` code), each a [`Receiver`] word, 0 while the key is up.
///
/// A key event passes through here in four steps, all in the UI task: [`begin`](Self::begin) classifies it and looks the entry up; the subscribers are offered the event and a nonzero
/// answer on a new down is a claim ([`claim_subscriber`](Self::claim_subscriber)); [`dispatch`](Self::dispatch) decides who receives it (consume, or pass to the stock walker) and clears
/// the entry at an up; while the stock walker runs, a module view that took a new down records itself ([`claim_view`](Self::claim_view)). The rules are docs/plans/shortcuts.md 8.5.
///
/// The verbs take `&self`: the route function of core/ui re-enters the capture (`key_claim`, `key_unwind`) while `dispatch` or `unwind` runs.
#[repr(C)]
pub struct KeyCapture {
    /// First: the info table publishes the counters, the hook's assembly adds to the first word.
    counters: Counters,
    entries: [Cell<u32>; KEYS],
    route: Cell<Option<Route>>,
    walked: Cell<Walked>,
}

/// The event being walked.
#[derive(Clone, Copy)]
struct Walked {
    code: PanelCode,
    /// Its key, when the key index is in the table.
    key: Option<FirmwareKey>,
    down: bool,
    /// A press that is not a repeat and not claimed by a view or a subscriber yet.
    new_down: bool,
    claimed: bool,
}

impl Walked {
    const NONE: Self = Self {
        code: PanelCode::new(0),
        key: None,
        down: false,
        new_down: false,
        claimed: false,
    };
}

impl KeyCapture {
    pub const fn new() -> Self {
        Self {
            counters: Counters::new(),
            entries: [const { Cell::new(0) }; KEYS],
            route: Cell::new(None),
            walked: Cell::new(Walked::NONE),
        }
    }

    /// Where the published table of receiver words starts, for a capture at `capture`.
    pub const fn entry_words(capture: *const Self) -> *const u32 {
        capture
            .cast::<u8>()
            .wrapping_add(core::mem::offset_of!(Self, entries))
            .cast()
    }

    /// Where the published table of counter words starts, for a capture at `capture`.
    pub const fn counter_words(capture: *const Self) -> *const u32 {
        capture
            .cast::<u8>()
            .wrapping_add(core::mem::offset_of!(Self, counters))
            .cast()
    }

    pub fn counters(&self) -> &Counters {
        &self.counters
    }

    /// The receiver of the key `code`, `None` while the key is up or the code has no entry.
    pub fn receiver(&self, code: PanelCode) -> Option<Receiver> {
        code.tracked().and_then(|key| self.entry(key))
    }

    /// Starts the event `code`/`flags`. A new down is a press without the repeat flag; the flag decides, never the entry. It records `Firmware` at once (a claim replaces it), over an entry
    /// left by an up that never came (counted `Stale`).
    pub fn begin(&self, code: PanelCode, flags: KeyFlags) {
        let key = code.tracked();
        let mut walked = Walked {
            code,
            key,
            down: flags.is_press(),
            new_down: false,
            claimed: false,
        };
        match key {
            None => self.counters.range.bump(),
            Some(key) if flags.is_new_down() => {
                if self.entry(key).is_some() {
                    self.counters.stale.bump();
                }
                self.set(key, Some(Receiver::Firmware));
                walked.new_down = true;
            }
            Some(_) => {}
        }
        self.walked.set(walked);
    }

    /// Subscriber `slot` answered nonzero for the event being walked: a claim when it is a new down and nobody claimed it. Returns whether it is the claim.
    pub fn claim_subscriber(&self, slot: SubscriberSlot) -> bool {
        let walked = self.walked.get();
        let Some(key) = walked.key.filter(|_| walked.new_down && !walked.claimed) else {
            return false;
        };
        self.walked.set(Walked {
            claimed: true,
            ..walked
        });
        self.set(key, Some(Receiver::Subscriber(slot)));
        self.counters.claimed_subscriber.bump();
        true
    }

    /// Is the event being walked, `code`, a new down that nobody has taken? The question of a module view before it uses the key.
    pub fn is_new_down(&self, code: PanelCode) -> bool {
        let walked = self.walked.get();
        walked.new_down && !walked.claimed && walked.code == code
    }

    /// A module view took the new down `code`: its entry becomes `View`. No effect unless [`is_new_down`](Self::is_new_down).
    pub fn claim_view(&self, code: PanelCode, cookie: ViewCookie) {
        let walked = self.walked.get();
        let Some(key) = walked.key.filter(|_| self.is_new_down(code)) else {
            return;
        };
        self.walked.set(Walked {
            claimed: true,
            ..walked
        });
        self.set(key, Some(Receiver::View(cookie)));
        self.counters.claimed_view.bump();
    }

    /// Decides the event being walked. `live` holds the subscriber slots that hold a subscriber. At an up the entry is cleared.
    /// A subscriber or orphan entry consumes; a view entry calls the route and consumes; a firmware entry or none passes to the stock walker.
    pub fn dispatch(&self, flags: KeyFlags, live: SlotSet) -> Disposition {
        let walked = self.walked.get();
        let Some(key) = walked.key else {
            return Disposition::Pass;
        };
        let disposition = match self.entry(key) {
            // its subscriber answered already (the walk offered it the event); a slot that is empty now went away with the key down
            Some(Receiver::Subscriber(slot)) => {
                if !live.contains(slot) {
                    self.counters.orphan.bump();
                }
                Disposition::Consume
            }
            Some(Receiver::View(cookie)) => {
                self.route_or_orphan(cookie, walked.code, flags);
                Disposition::Consume
            }
            Some(Receiver::Orphan) => {
                self.counters.orphan.bump();
                Disposition::Consume
            }
            Some(Receiver::Firmware) | None => Disposition::Pass,
        };
        if !walked.down {
            self.set(key, None);
        }
        disposition
    }

    /// The module view `cookie` lost its keys: every key that names it becomes `Orphan`, and when `call` the route gets a synthetic up for it first.
    pub fn unwind(&self, cookie: ViewCookie, call: bool) {
        let named = Some(Receiver::View(cookie));
        for key in FirmwareKey::each().filter(|&key| self.entry(key) == named) {
            // the entry is Orphan before the call: a route that unwinds again finds nothing
            self.set(key, Some(Receiver::Orphan));
            if let Some(route) = self.route.get().filter(|_| call) {
                route.deliver(cookie, key.panel_code(), KeyFlags::synthetic_up());
            }
        }
    }

    pub fn set_route(&self, route: Option<RouteFn>) {
        self.route.set(route.map(Route::new));
    }

    /// The hook skipped an event: the interrupt mask was nonzero.
    pub fn count_masked(&self) {
        self.counters.masked.bump();
    }

    fn route_or_orphan(&self, cookie: ViewCookie, code: PanelCode, flags: KeyFlags) {
        match self.route.get() {
            Some(route) => {
                self.counters.routed.bump();
                route.deliver(cookie, code, flags);
            }
            None => self.counters.orphan.bump(),
        }
    }

    fn entry(&self, key: FirmwareKey) -> Option<Receiver> {
        self.entries
            .get(key.index())
            .and_then(|word| Receiver::from_word(word.get()))
    }

    fn set(&self, key: FirmwareKey, receiver: Option<Receiver>) {
        if let Some(word) = self.entries.get(key.index()) {
            word.set(receiver.map_or(0, Receiver::to_word));
        }
    }
}

impl Default for KeyCapture {
    fn default() -> Self {
        Self::new()
    }
}
