//! A [`BindingSource`] over plain data, for the tests of the page and the stories. It plays the service and the binding list: it keeps the actions, resolves clashes by load order, captures the chord
//! that the host delivers while it is armed, and rebinds and resets. The sample data is made up.

extern crate std;

use super::{
    ActionId, ActionRow, BindingSource, Captured, Chord, ModuleKey, Refused, SaveRefusal, Scope,
    WrittenStores,
};
use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::key_range::KeyRange;
use dkrt_sdk::keys;
use std::vec::Vec;

struct Action {
    id: ActionId,
    module_key: ModuleKey,
    module: &'static str,
    label: &'static str,
    default: KeyPair,
    keys: KeyPair,
    page_only: bool,
    dropped: bool,
    /// The keys are an entry of the project's.
    in_project: bool,
}

/// One call the page made, in order, for a test to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    CaptureNext,
    CancelCapture,
    Rebind(ActionId, KeyPair, Scope),
    Reset(ActionId),
    /// The stock confirm was asked; its question names what the combination does on stock.
    ConfirmStock(&'static str),
}

pub struct FakeSource {
    actions: Vec<Action>,
    stock: Vec<(KeyPair, &'static str)>,
    armed: bool,
    /// The list changed since the page last asked.
    moved: bool,
    captured: Option<KeyPair>,
    no_project: bool,
    calls: Vec<Call>,
    refuse_capture: bool,
    refuse_confirm: bool,
    refuse_changes: Option<SaveRefusal>,
    can_change: bool,
}

/// `hold` + one `press` key.
pub fn chord(hold: u32, press: u32) -> KeyPair {
    KeyPair::new(hold as u8, KeyRange::single(press as u8))
}

impl FakeSource {
    /// No actions and no stock combinations.
    pub fn empty() -> FakeSource {
        FakeSource {
            actions: Vec::new(),
            stock: Vec::new(),
            armed: false,
            moved: false,
            captured: None,
            no_project: false,
            calls: Vec::new(),
            refuse_capture: false,
            refuse_confirm: false,
            refuse_changes: None,
            can_change: true,
        }
    }

    /// Adds an action at the end of the list (its module's actions stay together by the order of the calls).
    pub fn with_action(
        mut self,
        module: &'static str,
        label: &'static str,
        keys: KeyPair,
        page_only: bool,
    ) -> FakeSource {
        let id = ActionId(self.actions.len() as u64 + 1);
        // a module keeps its key when another goes
        let module_key = self
            .actions
            .iter()
            .find(|a| a.module == module)
            .map_or_else(
                || ModuleKey(self.actions.last().map_or(0, |a| a.module_key.0 + 1)),
                |a| a.module_key,
            );
        self.actions.push(Action {
            id,
            module_key,
            module,
            label,
            default: keys,
            keys,
            page_only,
            dropped: false,
            in_project: false,
        });
        self
    }

    /// The source refuses to start a capture (an action no key can fire).
    pub fn refusing_capture(mut self) -> FakeSource {
        self.refuse_capture = true;
        self
    }

    /// The stock confirm cannot open.
    pub fn refusing_confirm(mut self) -> FakeSource {
        self.refuse_confirm = true;
        self
    }

    /// The source refuses to rebind and to reset, saying `why`.
    pub fn refusing_changes(mut self, why: SaveRefusal) -> FakeSource {
        self.refuse_changes = Some(why);
        self
    }

    /// From now on the source refuses with `why`, for a story that shows a refusal.
    pub fn refuse_changes(&mut self, why: SaveRefusal) {
        self.refuse_changes = Some(why);
    }

    /// No project service is there.
    pub fn without_project(mut self) -> FakeSource {
        self.no_project = true;
        self
    }

    /// The last action added has no room in the shortcuts' table.
    pub fn dropped(mut self) -> FakeSource {
        if let Some(a) = self.actions.last_mut() {
            a.dropped = true;
        }
        self
    }

    /// The source cannot keep a change (`can_change` answers false): no device record.
    pub fn unable_to_change(mut self) -> FakeSource {
        self.can_change = false;
        self
    }

    /// Makes `keys` a stock combination that does `what`.
    pub fn with_stock(mut self, keys: KeyPair, what: &'static str) -> FakeSource {
        self.stock.push((keys, what));
        self
    }

    /// Three modules and eleven actions: three clashes (one with two modules), one page-only action, one stock combination in use. The firmware's behaviour named here is made up.
    pub fn sample() -> FakeSource {
        let trig = KeyRange::new(keys::TRIG1 as u8, 16);
        FakeSource::empty()
            .with_action(
                "TRACK MANAGER",
                "NEXT TRACK",
                chord(keys::FUNC, keys::RIGHT),
                false,
            )
            .with_action(
                "TRACK MANAGER",
                "PREVIOUS TRACK",
                chord(keys::FUNC, keys::LEFT),
                false,
            )
            .with_action(
                "TRACK MANAGER",
                "SOLO TRACK",
                KeyPair::new(keys::TRK as u8, trig),
                false,
            )
            .with_action("MANTRA", "NEXT MANTRA", chord(keys::FUNC, keys::DOWN), true)
            .with_action(
                "MANTRA",
                "PREVIOUS MANTRA",
                chord(keys::FUNC, keys::LEFT),
                true,
            )
            .with_action(
                "MANTRA",
                "RANDOM MANTRA",
                chord(keys::FUNC, keys::SRC),
                false,
            )
            .with_action(
                "MANTRA",
                "MUTE TRACKS",
                KeyPair::new(keys::TRK as u8, KeyRange::new(keys::TRIG1 as u8, 8)),
                false,
            )
            .with_action("LFO", "RETRIGGER LFO", chord(keys::FUNC, keys::PLAY), false)
            .with_action("LFO", "FREEZE LFO", chord(keys::FUNC, keys::STOP), false)
            .with_action("LFO", "SWAP SHAPE", chord(keys::PAGE_TRIG, keys::NO), false)
            .with_action(
                "LFO",
                "TRACK LFO",
                KeyPair::new(keys::TRK as u8, trig),
                false,
            )
            .with_stock(chord(keys::FUNC, keys::SRC), "OPEN THE SOURCE MENU")
            .with_stock(chord(keys::FUNC, keys::FLTR), "OPEN THE FILTER MENU")
    }

    /// The host plays the matcher: `keys` is the chord the user completed. It is captured only while the source is armed; otherwise it is the user's ordinary key and not the source's business.
    pub fn complete_chord(&mut self, keys: KeyPair) {
        if self.armed {
            self.armed = false;
            self.captured = Some(keys);
        }
    }

    /// The module is gone (unloaded): its actions leave the list.
    pub fn remove_module(&mut self, module: &str) {
        let before = self.actions.len();
        self.actions.retain(|a| a.module != module);
        self.moved |= self.actions.len() != before;
    }

    /// Whether the source waits for a chord.
    pub fn armed(&self) -> bool {
        self.armed
    }

    /// The keys of action `id` now.
    pub fn keys_of(&self, id: ActionId) -> Option<KeyPair> {
        self.actions.iter().find(|a| a.id == id).map(|a| a.keys)
    }

    /// The calls the page made.
    pub fn calls(&self) -> &[Call] {
        &self.calls
    }

    /// The modules of the actions before `index` that hold keys that clash with its own, each once, in load order: the first wins.
    fn modules_over(&self, index: usize) -> Vec<&'static str> {
        let keys = self.actions[index].keys;
        let mut modules: Vec<&'static str> = Vec::new();
        for a in self.actions[..index]
            .iter()
            .filter(|a| a.keys.clashes(&keys))
        {
            if !modules.contains(&a.module) {
                modules.push(a.module);
            }
        }
        modules
    }
}

impl BindingSource for FakeSource {
    fn sync(&mut self) -> bool {
        core::mem::take(&mut self.moved)
    }

    fn len(&self) -> usize {
        self.actions.len()
    }

    fn action(&self, index: usize) -> ActionRow<'_> {
        let a = &self.actions[index];
        let over = self.modules_over(index);
        ActionRow {
            id: a.id,
            module_key: a.module_key,
            module: a.module,
            label: a.label,
            keys: a.keys,
            clashed_by: over.first().copied(),
            page_only: a.page_only,
            changed: a.keys != a.default,
            dropped: a.dropped,
        }
    }

    fn can_change(&self) -> bool {
        self.can_change
    }

    fn has_project(&self) -> bool {
        !self.no_project
    }

    fn capture_next(&mut self, _id: ActionId) -> Result<(), Refused> {
        self.calls.push(Call::CaptureNext);
        if self.refuse_capture {
            return Err(Refused);
        }
        self.armed = true;
        Ok(())
    }

    fn cancel_capture(&mut self) {
        self.calls.push(Call::CancelCapture);
        self.armed = false;
        self.captured = None;
    }

    fn take_captured(&mut self) -> Captured {
        self.captured.take().map_or(Captured::Pending, |keys| {
            Captured::Chord(Chord {
                keys,
                source: [0, keys.hold(), 0, keys.press().first()],
            })
        })
    }

    fn rebind(
        &mut self,
        id: ActionId,
        chord: Chord,
        scope: Scope,
    ) -> Result<WrittenStores, SaveRefusal> {
        self.calls.push(Call::Rebind(id, chord.keys, scope));
        if let Some(why) = self.refuse_changes {
            return Err(why);
        }
        let mut written = WrittenStores::of(scope);
        if let Some(a) = self.actions.iter_mut().find(|a| a.id == id) {
            a.keys = chord.keys;
            // for every project, the project's own entry goes
            if a.in_project && scope == Scope::Device {
                written = written.and(WrittenStores::of(Scope::Project));
            }
            a.in_project = scope == Scope::Project;
        }
        Ok(written)
    }

    fn reset(&mut self, id: ActionId) -> Result<WrittenStores, SaveRefusal> {
        self.calls.push(Call::Reset(id));
        if let Some(why) = self.refuse_changes {
            return Err(why);
        }
        let mut written = WrittenStores::NONE;
        if let Some(a) = self.actions.iter_mut().find(|a| a.id == id) {
            a.keys = a.default;
            written = WrittenStores::of(if a.in_project {
                Scope::Project
            } else {
                Scope::Device
            });
            a.in_project = false;
        }
        Ok(written)
    }

    fn stock_action(&self, keys: &KeyPair) -> Option<&str> {
        self.stock
            .iter()
            .find(|(k, _)| k == keys)
            .map(|(_, what)| *what)
    }

    fn confirm_stock(&mut self, keys: &KeyPair) -> Result<(), Refused> {
        if let Some((_, what)) = self.stock.iter().find(|(k, _)| k == keys) {
            self.calls.push(Call::ConfirmStock(what));
        }
        if self.refuse_confirm {
            return Err(Refused);
        }
        Ok(())
    }
}
