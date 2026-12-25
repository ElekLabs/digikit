//! `Shortcuts`: the owner object of the service and its state machine. One key event goes in (`on_key`), the verdict says whether the stock firmware may see it.
//!
//! A binding is complete when its hold key is held and a key of its press range is pressed. The press key is claimed (a `Swallow` verdict on a press is a claim to core/input, which then sends the key's repeats and release to this service alone): the stock views
//! never see them, so a combination like [TRK]+[YES] does not also act as YES. The hold key is never swallowed (the stock firmware needs [TRK] itself). `on` runs with the index of
//! the press key in the range when the binding completes, and again for each further press of a key of the range while the hold key stays down (after the `off` of the earlier
//! press); `off` runs when the press key or the hold key is released; every other event passes, so a trig key pressed under [TRK] still selects a track.
use crate::actions::ActionRegistry;
use crate::bindings::{lacks_key, Added, Binding, KeyBindings};
pub use crate::chords::Verdict;
use crate::chords::{ChordMatcher, Fire, KeyFlags, Precedence};
use crate::key_range::KeyRange;
use crate::page::TopPage;
use crate::subscription::{subscribe, KeyRoutine};
use crate::tables::ModuleTables;
use core::marker::PhantomData;
use core::mem::MaybeUninit;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::KEY_GROUP_BASE;
use dkrt_abi::provider::{Consumer, ConsumerId, Provider, Status, Ticker};
use dkrt_abi::service::tick_phase;
use dkrt_sdk::{logk, E_TABLE_FULL};

/// The warn level flag of a log record.
const LOG_WARN: u16 = logk::L_WARN << logk::LEVEL_SHIFT;

/// Calls the hook has decided on and `run_pending` has not made yet.
pub const PENDING_MAX: usize = 16;

/// One call of a module's `on` or `off`, waiting for the UI pass. The owner is the callback's.
#[derive(Clone, Copy)]
struct Pending {
    call: Option<ModuleCallback>,
    /// The index of the press key in the binding's range.
    index: u32,
}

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
    /// The calls to make, oldest first: `head` is the oldest and `len` the count (a ring).
    pending: [Pending; PENDING_MAX],
    head: usize,
    len: usize,
    /// The held keys and the active binding.
    chords: ChordMatcher,
    /// The actions of every loaded module.
    actions: ActionRegistry,
    bindings: KeyBindings,
    /// Moves when a module comes or goes, the only times the actions and their bindings change.
    revision: u32,
    /// The routine of the key walk: the service's row of `key_subscribers` is made in `start_in` and cleared by the table when the service stops (`subscription.rs`).
    _routine: PhantomData<R>,
}

impl<R: KeyRoutine> Shortcuts<R> {
    pub const fn new() -> Shortcuts<R> {
        Shortcuts {
            pending: [Pending {
                call: None,
                index: 0,
            }; PENDING_MAX],
            head: 0,
            len: 0,
            chords: ChordMatcher::new(),
            actions: ActionRegistry::new(),
            bindings: KeyBindings::new(),
            revision: 0,
            _routine: PhantomData,
        }
    }

    /// Remember a call of a module's callback for `run_pending`. A full queue drops the call (a module that does not get its UI pass for 16 key events has other trouble).
    fn defer(&mut self, fire: Fire) {
        let Fire { call, index } = fire;
        if call.is_some() && self.len < PENDING_MAX {
            let at = (self.head + self.len) % PENDING_MAX;
            self.pending[at] = Pending { call, index };
            self.len += 1;
        }
    }

    /// Make the calls the key events decided on, in the order of the events (`on`, then `off` of a fast tap). The UI pass calls this (`Ticker::tick`), never the key hook:
    /// the hook runs inside the firmware's key walker and must not run module code. Each call is taken out of the queue before it runs, and the core runs it as its module (and
    /// refuses one whose module is gone: `detach` drops the calls of a module that unloads, so that is a stale call only).
    fn run_pending<C: CoreApi>(&mut self, core: &C) {
        while self.len > 0 {
            let p = self.pending[self.head];
            self.head = (self.head + 1) % PENDING_MAX;
            self.len -= 1;
            if let Some(call) = p.call {
                call.call(core, p.index);
            }
        }
    }

    /// The revision of the list of actions: a reader that saw this one has nothing new to read.
    pub fn revision(&self) -> u32 {
        self.revision
    }

    fn list_changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// Calls waiting for `run_pending`.
    pub fn pending(&self) -> usize {
        self.len
    }

    /// The chord matcher: the capture's state is read from it.
    pub fn chords(&self) -> &ChordMatcher {
        &self.chords
    }

    pub(crate) fn chords_mut(&mut self) -> &mut ChordMatcher {
        &mut self.chords
    }

    pub fn actions(&self) -> &ActionRegistry {
        &self.actions
    }

    pub fn actions_mut(&mut self) -> &mut ActionRegistry {
        &mut self.actions
    }

    pub fn bindings(&self) -> &KeyBindings {
        &self.bindings
    }

    pub fn bindings_mut(&mut self) -> &mut KeyBindings {
        &mut self.bindings
    }

    /// Drop the bindings of `owner` (its module unloads) and the calls of it that wait for `run_pending`. An active binding of the owner ends first, without calling `off`: its code is going away. The key state stays as it is,
    /// because the keys are still physically down: the first key stays held (a binding added later completes with it), and core/input still routes the second key's release to this service's slot (a reload turns it into an orphan).
    fn drop_owner(&mut self, owner: u8) {
        self.chords.end_owner(owner, &self.bindings);
        self.chords.end_capture_of(owner);
        self.bindings.unbind(owner);
        self.actions.remove(owner);
        let mut kept = 0;
        let mut i = 0;
        let mut q = self.pending;
        while i < self.len {
            let p = self.pending[(self.head + i) % PENDING_MAX];
            if p.call.is_some_and(|c| c.owner() != owner) {
                q[kept] = p;
                kept += 1;
            }
            i += 1;
        }
        self.pending = q;
        self.head = 0;
        self.len = kept;
    }

    /// One key event of the panel for the dispatch hook: `code` is the key's id in the event, `flags` the event's flags word (read with `[input.key_flags]`) of the device
    /// `core` runs as; a device the table does not know passes everything. It decides and queues the module's calls; it runs no module code (the UI pass does, `Ticker::tick`).
    ///
    /// A press that begins a chord asks core/ui which page is on top, once (`KeyRoutine::top_page`); the chord keeps the answer until its keys are up (`ChordScope`), and `Precedence` decides over it what may
    /// fire at the press that completes a binding. A release, a repeat and a key no binding waits for never ask.
    pub fn dispatch<C: CoreApi>(&mut self, core: &C, code: u32, flags: u32) -> Verdict {
        let Some(p) = DeviceProfile::by_id(core.device_id()) else {
            return Verdict::Pass;
        };
        let key = p.logical_key(code);
        self.on_key(
            &p,
            code,
            KeyFlags::classify(&p, flags),
            || R::top_page(core),
            |page| Precedence::at_press(core, &p, page, key, flags),
        )
    }

    /// One key event of the panel: `code` is the device's panel code, `flags` are [`key_flags`]. A code that no logical key of the device has passes.
    /// It only decides: the `on` and `off` of a binding are queued (`run_pending` makes them in the UI pass), so no module code runs inside the firmware's key walker. `rule` says what may fire at a press
    /// that completes a binding (`ChordMatcher::press`), over the page `ask` found when the chord began.
    pub fn on_key(
        &mut self,
        profile: &DeviceProfile,
        code: u32,
        flags: u32,
        ask: impl FnOnce() -> Option<TopPage>,
        rule: impl FnOnce(Option<TopPage>) -> Precedence,
    ) -> Verdict {
        let key = profile.logical_key(code);
        if key == 0 {
            return Verdict::Pass;
        }
        if flags & KeyFlags::RELEASE != 0 {
            if let Some(fire) = self.chords.release(key, &self.bindings) {
                self.defer(fire);
            }
            // the verdict of an up is ignored: core/input sends it to the receiver of the press
            return Verdict::Pass;
        }
        // a repeat: the receiver of the press has it, and no binding fires twice. The flag decides, not `held`
        if flags & KeyFlags::REPEAT != 0 {
            return Verdict::Pass;
        }
        // the page on top is asked once per key press, by whoever needs it first
        let mut ask = Some(ask);
        let mut top: Option<Option<TopPage>> = None;
        let mut page = || *top.get_or_insert_with(|| ask.take().and_then(|f| f()));
        // a capture belongs to the page that started it: with that page gone or covered it ends here, and this key is an ordinary one
        if self.chords.has_capture() {
            let now = page();
            self.chords.keep_capture_on(now.as_ref());
        }
        if self.chords.capturing() {
            return self.chords.press_captured(key, |k| group_of(profile, k));
        }
        let (verdict, fires) = self.chords.press(key, &self.bindings, page, rule);
        for fire in fires.iter() {
            self.defer(fire);
        }
        verdict
    }

    /// Bind the action `action` of module `owner` to the keys `hold` and `press` name on the device of `profile`. An action the module does not declare, or one that fires nothing, is
    /// no binding. A clash with an earlier owner's keys, and a key the device lacks, are logged and the binding is `clashed` or `inactive`; only a full table is an error.
    fn bind<C: CoreApi>(
        &mut self,
        core: &C,
        owner: u8,
        profile: Option<&DeviceProfile>,
        action: u32,
        hold: u16,
        press: u16,
    ) -> Result<(), Status> {
        let Some(found) = self.actions.find(owner, action).filter(|a| a.is_trigger()) else {
            return Ok(());
        };
        let keys = self
            .bindings
            .resolve(action, self.bindings.declared(profile, hold, press));
        let b = Binding {
            owner,
            keys,
            clashed: false,
            inactive: lacks_key(profile, keys),
            on: found.on(),
            off: found.off(),
            scope: found.scope(),
            action,
            label: found.label(),
        };
        let log_keys = [u32::from(keys.hold()), u32::from(keys.press().first())];
        match self.bindings.bind(b) {
            Added::Enabled => Ok(()),
            Added::Clashed { owner: keeper } => {
                // not an error: the module loads, its shortcut does nothing
                // SAFETY: a plain log record of the core.
                unsafe {
                    core.log(
                        logk::SHORTCUT_CLASH,
                        LOG_WARN,
                        [
                            u32::from(owner),
                            u32::from(keeper),
                            log_keys[0],
                            log_keys[1],
                            0,
                        ],
                    )
                };
                Ok(())
            }
            Added::Inactive => {
                // SAFETY: as above.
                unsafe {
                    core.log(
                        logk::SHORTCUT_INACTIVE,
                        LOG_WARN,
                        [u32::from(owner), log_keys[0], log_keys[1], 0, 0],
                    )
                };
                Ok(())
            }
            Added::Full => Err(E_TABLE_FULL),
        }
    }

    /// Register the actions of the module `consumer` and bind its default keys, as far as they go: the first error is the answer and what was done stays (`attach` undoes it).
    fn attach_tables<C: CoreApi>(
        &mut self,
        core: &C,
        consumer: &Consumer<'_>,
    ) -> Result<(), Status> {
        let owner = consumer.id().get();
        let tables = ModuleTables::of(core, consumer);
        let mut result = Ok(());
        tables.actions(|action| {
            if result.is_ok() {
                result = self.actions.register(action);
            }
        })?;
        result?;
        let profile = DeviceProfile::by_id(core.device_id());
        tables.key_bindings(|item| {
            if u32::from(item.press()) > KEY_GROUP_BASE {
                self.actions.mark_grouped(owner, item.action());
            }
            if result.is_ok() {
                result = self.bind(
                    core,
                    owner,
                    profile.as_ref(),
                    item.action(),
                    item.hold(),
                    item.press(),
                );
            }
        })?;
        result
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

    /// A module comes up: its actions are registered, then each default key binding it declares binds the action it names (`ModuleTables` reads both tables from the loaded module). A
    /// binding that clashes with another module's keys stays, `clashed`, and the log says so; a module whose tables do not fit is refused (`E_TABLE_FULL`), and one whose tables are
    /// damaged is refused (`E_FORMAT`). A refused attach leaves nothing of the module behind (`drop_owner`): the core's walk does not detach the provider that refused (a module
    /// without records is refused after its actions were registered), so this undoes its own work.
    fn attach(&mut self, core: &C, consumer: &Consumer<'_>) -> Result<(), Status> {
        let owner = consumer.id().get();
        let result = self.attach_tables(core, consumer);
        if result.is_err() {
            self.drop_owner(owner);
        }
        self.list_changed();
        result
    }

    /// A module unloads (also one that never attached, or only in part): close its collection and drop its bindings and queued calls (`drop_owner`). It never calls module
    /// code, `off` of an active binding included.
    fn detach(&mut self, _core: &C, consumer: ConsumerId) {
        self.drop_owner(consumer.get());
        self.list_changed();
    }
}

impl<C: CoreApi, R: KeyRoutine> Ticker<C> for Shortcuts<R> {
    /// The UI pass: make the `on` and `off` calls that the key hook queued, in order, in the early phase only.
    fn tick(&mut self, core: &C, phase: u32) {
        if phase == tick_phase::EARLY {
            self.run_pending(core);
        }
    }
}
