//! `Shortcuts`: the owner object of the service and its state machine. One key event goes in (`on_key`), the verdict says whether the stock firmware may see it.
//!
//! A binding is complete when its hold key is held and a key of its press range is pressed. The press key is claimed (a `Swallow` verdict on a press is a claim to core/input, which then sends the key's repeats and release to this service alone): the stock views
//! never see them, so a combination like [TRK]+[YES] does not also act as YES. The hold key is never swallowed (the stock firmware needs [TRK] itself). `on` runs with the index of
//! the press key in the range when the binding completes, and again for each further press of a key of the range while the hold key stays down (after the `off` of the earlier
//! press); `off` runs when the press key or the hold key is released; every other event passes, so a trig key pressed under [TRK] still selects a track.
use crate::bindings::{Binding, KeyBindings};
pub use crate::chords::Verdict;
use crate::chords::{ChordMatcher, KeyFlags, ModePress, Precedence};
use crate::key_range::KeyRange;
use crate::page::OnTop;
use crate::pending_calls::PendingCalls;
use crate::subscription::{subscribe, KeyRoutine};
use core::marker::PhantomData;
use core::mem::MaybeUninit;
use dkrt_abi::binding::ActionInfo;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::provider::{ConsumerId, Provider, Status, Ticker};
use dkrt_abi::service::tick_phase;
use dkrt_sdk::OK;

/// The key group of `profile` that has the logical key `key`, as a press range (the first when two overlap).
fn group_of(profile: &DeviceProfile, key: u32) -> Option<KeyRange> {
    profile
        .key_groups
        .iter()
        .filter(|g| g.count != 0)
        .find(|g| key >= u32::from(g.first) && key - u32::from(g.first) < u32::from(g.count))
        .map(|g| KeyRange::new(g.first, g.count))
}

/// The owner object of the service: no key held, no binding, nothing active, nothing pending. The file's cell holds the one instance (`Provider::start_in`), and everything
/// that reaches it (the part functions, the key hook, the builder call) runs in the UI task, so the fields need no lock.
pub struct Shortcuts<R: KeyRoutine> {
    /// The calls the key events decided on and the UI pass has not made yet.
    pending: PendingCalls,
    /// The held keys and the active binding.
    chords: ChordMatcher,
    /// The one table derived from the core's binding list, with the revision it was read at.
    bindings: KeyBindings,
    /// The routine of the key walk: the service's row of `key_subscribers` is made in `start_in` and cleared by the table when the service stops (`subscription.rs`).
    _routine: PhantomData<R>,
}

impl<R: KeyRoutine> Shortcuts<R> {
    pub const fn new() -> Shortcuts<R> {
        Shortcuts {
            pending: PendingCalls::new(),
            chords: ChordMatcher::new(),
            bindings: KeyBindings::new(),
            _routine: PhantomData,
        }
    }

    /// The revision of the list of actions: a reader that saw this one has nothing new to read. It is the revision the table was built at.
    pub fn revision(&self) -> u32 {
        self.bindings.revision()
    }

    /// Read the table again when the core's binding list moved (a module came or went), and drop what belonged to what is gone: the active press ends without `off` and a capture for
    /// an action that is gone, or loaded anew, ends.
    pub fn refresh<C: CoreApi>(&mut self, core: &C) {
        // a tick or a key with nothing moved costs the revision read alone
        if !self.bindings.is_behind(core) {
            return;
        }
        let active = self.chords.active(&self.bindings).copied();
        let profile = DeviceProfile::by_id(core.device_id());
        if !self.bindings.refresh(core, profile.as_ref()) {
            return;
        }
        self.chords.follow(active, &self.bindings);
        let gone = self.chords.capture().target().is_some_and(|t| {
            let mut info = ActionInfo::EMPTY;
            core.load_generation(t.owner) != t.generation || core.action(t.target, &mut info) != OK
        });
        if gone {
            self.chords.cancel_capture();
        }
    }

    /// End a capture whose page is no longer on top: a page that closed, or whose module was unloaded. A key press asks too (`on_key`), so no key is ever taken for a page that is gone.
    fn end_capture_off_page<C: CoreApi>(&mut self, core: &C) {
        if self.chords.has_capture() {
            self.chords.keep_capture_on(R::on_top(core).page());
        }
    }

    /// Calls waiting for the UI pass.
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// The chord matcher: the capture's state is read from it.
    pub fn chords(&self) -> &ChordMatcher {
        &self.chords
    }

    pub(crate) fn chords_mut(&mut self) -> &mut ChordMatcher {
        &mut self.chords
    }

    pub fn bindings(&self) -> &KeyBindings {
        &self.bindings
    }

    pub fn bindings_mut(&mut self) -> &mut KeyBindings {
        &mut self.bindings
    }

    /// One key event of the panel for the dispatch hook: `code` is the key's id in the event, `flags` the event's flags word (read with `[input.key_flags]`) of the device
    /// `core` runs as; a device the table does not know passes everything. It decides and queues the module's calls; it runs no module code (the UI pass does, `Ticker::tick`).
    ///
    /// A press that begins a chord asks core/ui which page is on top, once (`KeyRoutine::on_top`); the chord keeps the answer until its keys are up (`ChordScope`), and `Precedence` decides over it what may
    /// fire at the press that completes a binding. A release, a repeat and a key no binding waits for never ask.
    ///
    /// The table is not read here: the key walker runs no project or settings code. A key between a change and the next tick is matched against the table as it was, and nothing
    /// wrong can fire: the call is only queued, and the tick reads the list before it runs the queue, where a call for another load of the module's file is dropped
    /// (`PendingCalls::run`) and the core does nothing for a target that is gone (`CoreApi::fire`). A binding the user just moved fires its old keys once more at most.
    pub fn dispatch<C: CoreApi>(&mut self, core: &C, code: u32, flags: u32) -> Verdict {
        let Some(p) = DeviceProfile::by_id(core.device_id()) else {
            return Verdict::Pass;
        };
        let key = p.logical_key(code);
        let class = KeyFlags::classify(&p, flags);
        // the screen is read once for a key, by whoever needs it first
        let mut seen = None;
        if self.mode_takes(core, &p, key, class, &mut seen) {
            return Verdict::Swallow;
        }
        self.on_key(
            &p,
            code,
            class,
            || seen.unwrap_or_else(|| R::on_top(core)),
            |top| Precedence::at_press(core, &p, top, key, flags),
        )
    }

    /// The mode's part of a key event: whether the mode takes this press. A taken key is held for the bindings but fires none, and its release queues the mode's call
    /// (`on_key` still sees that release). With a capture waiting, the key is the capture's. `seen` receives what was on top, when it was read.
    fn mode_takes<C: CoreApi>(
        &mut self,
        core: &C,
        profile: &DeviceProfile,
        key: u32,
        flags: u32,
        seen: &mut Option<OnTop>,
    ) -> bool {
        if key == 0 || flags & KeyFlags::REPEAT != 0 {
            return false;
        }
        let mode = R::mode();
        if flags & KeyFlags::RELEASE != 0 {
            if let Some(call) = mode.with(core, |m| m.release(key)) {
                self.pending.defer_key(call);
            }
            return false;
        }
        // the screen is read only for a key that a mode has
        if self.chords.capturing() || !mode.with(core, |m| m.has(key)) {
            return false;
        }
        let top = *seen.insert(R::on_top(core));
        // free: the main page, and no other key that the firmware sees held besides the mode's own
        let free = top == OnTop::Main
            && !self.chords.held().any(|other| {
                other != key
                    && !mode.with(core, |m| m.has(other))
                    && R::key_down(core, profile.key_code(other))
            });
        let ModePress::Taken(call) = mode.with(core, |m| m.press(key, free)) else {
            return false;
        };
        self.chords.hold(key, &self.bindings, top);
        if let Some(call) = call {
            self.pending.defer_key(call);
        }
        true
    }

    /// One key event of the panel: `code` is the device's panel code, `flags` are [`key_flags`]. A code that no logical key of the device has passes.
    /// It only decides: the `on` and `off` of a binding are queued (`PendingCalls::run` makes them in the UI pass), so no module code runs inside the firmware's key walker. `rule` says what may fire at a press
    /// that completes a binding (`ChordMatcher::press`), over the page `ask` found when the chord began.
    pub fn on_key(
        &mut self,
        profile: &DeviceProfile,
        code: u32,
        flags: u32,
        ask: impl FnOnce() -> OnTop,
        rule: impl FnOnce(OnTop) -> Precedence,
    ) -> Verdict {
        let key = profile.logical_key(code);
        if key == 0 {
            return Verdict::Pass;
        }
        if flags & KeyFlags::RELEASE != 0 {
            if let Some(fire) = self.chords.release(key, &self.bindings) {
                self.pending.defer(fire);
            }
            // the verdict of an up is ignored: core/input sends it to the receiver of the press
            return Verdict::Pass;
        }
        // a repeat: the receiver of the press has it, and no binding fires twice. The flag decides, not `held`
        if flags & KeyFlags::REPEAT != 0 {
            return Verdict::Pass;
        }
        // what is on top is asked once per key press, by whoever needs it first
        let mut ask = Some(ask);
        let mut top: Option<OnTop> = None;
        let mut on_top = || *top.get_or_insert_with(|| ask.take().map_or(OnTop::Other, |f| f()));
        // a capture belongs to the page that started it: with that page gone or covered it ends here, and this key is an ordinary one
        if self.chords.has_capture() {
            self.chords.keep_capture_on(on_top().page());
        }
        if self.chords.capturing() {
            return self.chords.press_captured(key, |k| group_of(profile, k));
        }
        let (verdict, fires) = self.chords.press(key, &self.bindings, on_top, rule);
        for fire in fires.iter() {
            self.pending.defer(fire);
        }
        verdict
    }

    /// The binding that is active now (for a hint or a test).
    pub fn active(&self) -> Option<&Binding> {
        self.chords.active(&self.bindings)
    }
}

impl<C: CoreApi, R: KeyRoutine> Provider<C> for Shortcuts<R> {
    /// The state is made where it lives: all-zero bytes are the initial state (see `Shortcuts::new`; `tests/state.rs` checks it), so this is one fill and no copy of
    /// the 1.4 kB through the stack.
    ///
    /// Then the key routine takes its row of the shared table `key_subscribers` (`subscribe`): a refusal (the image has no table, or it is full) fails the start, so a module that needs
    /// the service is refused instead of binding keys that no one delivers. The table runs in the UI task, the one task of the key walk. The routine may fire before the file's cell holds
    /// the instance: it finds none and the stock walker runs.
    ///
    /// There is no `stop`: the row is the table's to clear. When the service stops the table writes the vacant value (null) over it, before the file's memory is freed.
    fn start_in(core: &C, slot: &mut MaybeUninit<Shortcuts<R>>) -> Result<(), Status> {
        // SAFETY: every field of `Shortcuts` is valid as zero bytes (integers, `None` callbacks, null pointers, the closed gate, a marker).
        unsafe { slot.as_mut_ptr().write_bytes(0, 1) };
        subscribe::<C, R>(core)
    }

    /// A module that goes, at an unload or before a reload, takes its mode with it.
    fn detach(&mut self, core: &C, consumer: ConsumerId) {
        R::mode().with(core, |m| m.end(consumer.get()));
    }
}

impl<C: CoreApi, R: KeyRoutine> Ticker<C> for Shortcuts<R> {
    /// The UI pass, early phase only: read the table again when the core's list moved, end a capture whose page is gone, then make the calls the key hook queued, in order.
    fn tick(&mut self, core: &C, phase: u32) {
        if phase == tick_phase::EARLY {
            self.refresh(core);
            self.end_capture_off_page(core);
            self.pending.run(core);
        }
    }
}
