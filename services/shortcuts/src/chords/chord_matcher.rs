//! `ChordMatcher`: which binding is active, and the calls a key event decides on.
//!
//! A binding is complete when its hold key is held and a key of its press range is pressed. The press key is claimed (a `Swallow` verdict on a press is a claim to core/input, which then sends the key's repeats and release to this service alone): the stock views
//! never see them, so a combination like [TRK]+[YES] does not also act as YES. The hold key is never swallowed (the stock firmware needs [TRK] itself). `on` runs with the index of
//! the press key in the range when the binding completes, and again for each further press of a key of the range while the hold key stays down (after the `off` of the earlier
//! press); `off` runs when the press key or the hold key is released; every other event passes, so a trig key pressed under [TRK] still selects a track.
use super::{Capture, CapturePhase, CaptureTarget, ChordScope, KeyState, Precedence};
use crate::bindings::{Binding, KeyBindings};
use crate::key_range::KeyRange;
use crate::page::{OnTop, TopPage};
use dkrt_abi::binding::TargetId;

/// What the key-dispatch hook does with the event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// The stock firmware sees the event.
    Pass,
    /// A shortcut took the event: the stock firmware does not see it.
    Swallow,
}

/// One call a key event decided on: the action to fire, the load of its module the binding was made for, the index of the press key in the binding's range and the edge.
#[derive(Clone, Copy)]
pub struct Fire {
    pub owner: u8,
    pub generation: u16,
    pub target: TargetId,
    pub index: u32,
    pub down: bool,
}

impl Fire {
    fn of(b: &Binding, index: u32, down: bool) -> Fire {
        Fire {
            owner: b.owner,
            generation: b.generation,
            target: b.target,
            index,
            down,
        }
    }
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
    /// The next chord taken instead of fired (`Capture`): while it waits every press is its, and `press` is not asked.
    capture: Capture,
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
            capture: Capture::new(),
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
        ask: impl FnOnce() -> OnTop,
        rule: impl FnOnce(OnTop) -> Precedence,
    ) -> (Verdict, Fires) {
        self.down(key, table);
        let held = self.held;
        let completes = table.completes(key, |k| held.is_held(k));
        if completes || table.starts(key) {
            self.scope.decide(ask);
        }
        if !completes {
            return (Verdict::Pass, Fires::NONE);
        }
        let rule = rule(self.scope.top());
        // another binding of the same hold key does not start while one is active; a press of the active binding's range fires it again
        if let Some((i, index)) = table.completed(key, |k| held.is_held(k), &rule) {
            if self.active == NONE || self.active == i + 1 {
                if let Some(b) = table.get(i).copied() {
                    let mut fires = Fires::NONE;
                    if self.active != NONE {
                        // the earlier press of the group is over: its `off` first, so every `on` has its `off`
                        let earlier = b.keys.press().contains(u32::from(self.active_key));
                        fires.calls[0] = Some(Fire::of(&b, earlier.unwrap_or(0), false));
                        fires.calls[1] = Some(Fire::of(&b, index, true));
                    } else {
                        fires = Fires::one(Fire::of(&b, index, true));
                    }
                    self.active = i + 1;
                    self.active_key = key as u8;
                    return (Verdict::Swallow, fires);
                }
            }
        }
        (Verdict::Pass, Fires::NONE)
    }

    /// `key` is down now; a hold key with no other hold key down ends the scope of an earlier chord.
    fn down(&mut self, key: u32, table: &KeyBindings) {
        let mut others = self.held;
        others.release(key);
        if table.starts(key) && !table.hold_down(|k| others.is_held(k)) {
            self.scope.end();
        }
        self.held.press(key);
    }

    /// A new press of `key` that another rule took (the mode of a module): no binding fires for it, but it is held, so a binding with `key` as its hold key completes
    /// with a later press.
    pub fn hold(&mut self, key: u32, table: &KeyBindings, top: OnTop) {
        self.down(key, table);
        if table.starts(key) {
            self.scope.decide(|| top);
        }
    }

    /// The keys that are held. A key whose release the firmware did not send is still among them: the caller asks the firmware about each.
    pub fn held(&self) -> KeyState {
        self.held
    }

    /// Whether a capture waits: the next key press is `press_captured`'s, not `press`'s.
    pub fn capturing(&self) -> bool {
        self.capture.is_waiting()
    }

    /// The logical key `key` went down while a capture waits: the capture takes it and the stock firmware never sees it (a claim, the hold key of the chord too: a stock view that the key opens
    /// would cover the page that is asking). No binding fires. `group_of` is the key group that has a key on the device.
    pub fn press_captured(
        &mut self,
        key: u32,
        group_of: impl Fn(u32) -> Option<KeyRange>,
    ) -> Verdict {
        self.held.press(key);
        self.capture.press(key, group_of);
        Verdict::Swallow
    }

    /// The capture: its state and its verbs (`start`, `cancel`).
    pub fn capture(&self) -> &Capture {
        &self.capture
    }

    /// Take the next chord for `target` for the page `page` that is on top (`Capture::start`).
    pub fn capture_next(&mut self, target: CaptureTarget, page: &TopPage) {
        self.capture.start(target, page);
    }

    /// The capture ends when the page it was started on is not on top (`Capture::keep_on`); `top` is core/ui's answer now.
    pub fn keep_capture_on(&mut self, top: Option<&TopPage>) {
        self.capture.keep_on(top);
    }

    /// Whether a capture is in progress or kept (not idle): the page it belongs to decides whether it goes on.
    pub fn has_capture(&self) -> bool {
        self.capture.phase() != CapturePhase::Idle
    }

    /// End the capture and forget its result (`Capture::cancel`).
    pub fn cancel_capture(&mut self) {
        self.capture.cancel();
    }

    /// The logical key `key` went up: the `off` of the active binding when this key or its hold key ended it.
    pub fn release(&mut self, key: u32, table: &KeyBindings) -> Option<Fire> {
        self.held.release(key);
        self.capture.release(key);
        let held = self.held;
        if !table.hold_down(|k| held.is_held(k)) {
            self.scope.end();
        }
        let b = self.active(table).copied()?;
        if u32::from(b.keys.hold()) == key || key == u32::from(self.active_key) {
            let index = b.keys.press().contains(u32::from(self.active_key));
            self.active = NONE;
            return Some(Fire::of(&b, index.unwrap_or(0), false));
        }
        None
    }

    /// The table was read again: the binding that was active (`was`) is followed to its place in `table`. One that is gone, or whose module was loaded anew, ends without its `off` (its
    /// code went away). The held keys stay as they are, because the keys are still physically down.
    pub fn follow(&mut self, was: Option<Binding>, table: &KeyBindings) {
        self.active = was.and_then(|b| table.position(&b)).map_or(NONE, |i| i + 1);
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
