//! `ChordMatcher`: which binding is active, and the calls a key event decides on.
//!
//! A binding is complete when its hold key is held and a key of its press range is pressed. The press key is claimed (a `Swallow` verdict on a press is a claim to core/input, which then sends the key's repeats and release to this service alone): the stock views
//! never see them, so a combination like [TRK]+[YES] does not also act as YES. The hold key is never swallowed (the stock firmware needs [TRK] itself). `on` runs with the index of
//! the press key in the range when the binding completes, and again for each further press of a key of the range while the hold key stays down (after the `off` of the earlier
//! press); `off` runs when the press key or the hold key is released; every other event passes, so a trig key pressed under [TRK] still selects a track.
use super::{ChordScope, KeyState, Precedence};
use crate::bindings::{Binding, KeyBindings};
use crate::page::TopPage;
use dkrt_abi::module_callback::ModuleCallback;

/// What the key-dispatch hook does with the event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// The stock firmware sees the event.
    Pass,
    /// A shortcut took the event: the stock firmware does not see it.
    Swallow,
}

/// One call a key event decided on: a module's callback and the index of the press key in the binding's range.
#[derive(Clone, Copy)]
pub struct Fire {
    pub call: Option<ModuleCallback>,
    pub index: u32,
}

/// The calls one event decided on, in order (the `off` of an earlier press of the group, then the `on`).
#[derive(Clone, Copy)]
pub struct Fires {
    calls: [Option<Fire>; 2],
}

impl Fires {
    pub const NONE: Fires = Fires { calls: [None; 2] };

    fn one(fire: Fire) -> Fires {
        Fires {
            calls: [Some(fire), None],
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = Fire> + '_ {
        self.calls.iter().flatten().copied()
    }
}

/// No binding is active.
const NONE: usize = 0;

/// The held keys and the binding that is active. All-zero bytes are the initial state.
pub struct ChordMatcher {
    held: KeyState,
    /// The page the chord in progress was started on (docs/plans/shortcuts.md 8.6a).
    scope: ChordScope,
    /// The binding that is active (its `on` ran, no key of it has been released since): its index in the table plus 1; 0 when none (so all-zero bytes are the initial state).
    active: usize,
    /// The press key that made `active` active (its release ends the binding).
    active_key: u8,
}

impl ChordMatcher {
    pub const fn new() -> ChordMatcher {
        ChordMatcher {
            held: KeyState::new(),
            scope: ChordScope::new(),
            active: NONE,
            active_key: 0,
        }
    }

    /// The logical key `key` went down as a new press (a repeat never reaches here): the verdict, and the calls to queue.
    ///
    /// A hold key that goes down with no other hold key down begins a chord and asks `ask` once for the page on top; the chord keeps that answer until all its hold keys are up: the scope of a chord is the page
    /// that was on top when its hold key went down. A key that no binding waits for asks nothing. A chord is anchored by its hold key alone: the firmware does not always send the release of a key (a stock view
    /// that the press opened can take it), so a press key that is down in the state from before neither keeps the scope of an earlier chord nor begins one. `rule` says, for the kept page, which bindings may fire
    /// at a press that completes one (`Precedence`).
    pub fn press(
        &mut self,
        key: u32,
        table: &KeyBindings,
        ask: impl FnOnce() -> Option<TopPage>,
        rule: impl FnOnce(Option<TopPage>) -> Precedence,
    ) -> (Verdict, Fires) {
        let mut others = self.held;
        others.release(key);
        if table.starts(key) && !table.hold_down(|k| others.is_held(k)) {
            self.scope.end();
        }
        self.held.press(key);
        let held = self.held;
        let completes = table.completes(key, |k| held.is_held(k));
        if completes || table.starts(key) {
            self.scope.decide(ask);
        }
        if !completes {
            return (Verdict::Pass, Fires::NONE);
        }
        let rule = rule(self.scope.page());
        // another binding of the same hold key does not start while one is active; a press of the active binding's range fires it again
        if let Some((i, index)) = table.completed(key, |k| held.is_held(k), &rule) {
            if self.active == NONE || self.active == i + 1 {
                if let Some(b) = table.get(i).copied() {
                    let mut fires = Fires::NONE;
                    if self.active != NONE {
                        // the earlier press of the group is over: its `off` first, so every `on` has its `off`
                        let earlier = b.keys.press().contains(u32::from(self.active_key));
                        fires.calls[0] = Some(Fire {
                            call: b.off,
                            index: earlier.unwrap_or(0),
                        });
                        fires.calls[1] = Some(Fire { call: b.on, index });
                    } else {
                        fires = Fires::one(Fire { call: b.on, index });
                    }
                    self.active = i + 1;
                    self.active_key = key as u8;
                    return (Verdict::Swallow, fires);
                }
            }
        }
        (Verdict::Pass, Fires::NONE)
    }

    /// The logical key `key` went up: the `off` of the active binding when this key or its hold key ended it.
    pub fn release(&mut self, key: u32, table: &KeyBindings) -> Option<Fire> {
        self.held.release(key);
        let held = self.held;
        if !table.hold_down(|k| held.is_held(k)) {
            self.scope.end();
        }
        let b = self.active(table).copied()?;
        if u32::from(b.keys.hold()) == key || key == u32::from(self.active_key) {
            let index = b.keys.press().contains(u32::from(self.active_key));
            self.active = NONE;
            return Some(Fire {
                call: b.off,
                index: index.unwrap_or(0),
            });
        }
        None
    }

    /// The active binding ends without its `off`, when it belongs to `owner` (its code is going away). The held keys stay as they are, because the keys are still physically down.
    pub fn end_owner(&mut self, owner: u8, table: &KeyBindings) {
        if self.active(table).is_some_and(|b| b.owner == owner) {
            self.active = NONE;
        }
    }

    /// The binding that is active now (for a hint or a test).
    pub fn active<'a>(&self, table: &'a KeyBindings) -> Option<&'a Binding> {
        self.active.checked_sub(1).and_then(|i| table.get(i))
    }
}

impl Default for ChordMatcher {
    fn default() -> Self {
        Self::new()
    }
}
