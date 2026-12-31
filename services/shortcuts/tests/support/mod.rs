#![allow(dead_code)] // each test file uses some of it
//! Shared by the test files of the service: the owner over a routine address that names no code, and a core whose image has the shared table `key_subscribers`.
use core::cell::Cell;
use dkrt_abi::binding::{ActionRow, BindingRow, SourceKind, TargetId};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::KEY_GROUP_BASE;
use dkrt_abi::provider::{name_hash, Status};
use dkrt_abi::shared::Shared;
use dkrt_sdk::module_owner::ModuleOwner;
use dkrt_svc_shortcuts::chords::KeyMode;
use dkrt_svc_shortcuts::module_calls::{CaptureResult, Entry, CAPTURE_CLASH, CAPTURE_INACTIVE};
use dkrt_svc_shortcuts::page::{OnTop, TopPage};
use dkrt_svc_shortcuts::shortcuts::Shortcuts;
use dkrt_svc_shortcuts::subscription::{KeyRoutine, TABLE};
use dkrt_test_support::{FakeCore, Readers, TableDesc};

/// The address the fake routine stands for.
pub const ROUTINE: u32 = 0x4011_0040;
/// Rows of the fake table (the device value is 16; a test that fills it needs the number).
pub const ROWS: u16 = 3;
/// The firmware number of the first row.
pub const FIRST: u16 = 0;

/// The owner of the module loaded as `id` (record + 1).
pub fn owner(id: u8) -> ModuleOwner {
    ModuleOwner::from_id(id).unwrap()
}

pub struct FakeRoutine;

thread_local! {
    /// The page core/ui answers with now (a test thread has its own), and how many times it was asked.
    static TOP: Cell<Option<TopPage>> = const { Cell::new(None) };
    static QUESTION: Cell<bool> = const { Cell::new(false) };
    static ASKED: Cell<u32> = const { Cell::new(0) };
    /// Whether the firmware's main page is on top when no page and no question is, and the mode's cell of this test thread.
    static MAIN_PAGE: Cell<bool> = const { Cell::new(true) };
    /// The firmware's ids of the keys that are held.
    static DOWN: core::cell::RefCell<Vec<u32>> = const { core::cell::RefCell::new(Vec::new()) };
    static MODE: &'static Shared<KeyMode> = Box::leak(Box::new(Shared::new(KeyMode::new())));
}

impl FakeRoutine {
    /// Core/ui answers with `page` (None: no module page is on top) from now on, and the count of questions starts again.
    pub fn answer(page: Option<TopPage>) {
        TOP.set(page);
        QUESTION.set(false);
        ASKED.set(0);
    }

    /// The firmware asks a question from now on.
    pub fn ask_question() {
        FakeRoutine::answer(None);
        QUESTION.set(true);
    }

    /// The firmware sees the keys of these ids held.
    pub fn hold_keys(ids: &[u32]) {
        DOWN.with_borrow_mut(|down| {
            down.clear();
            down.extend_from_slice(ids);
        });
    }

    /// A menu, a popup or a question is over the main page (`false`), or nothing is (`true`, the start).
    pub fn show_main_page(on_top: bool) {
        MAIN_PAGE.set(on_top);
    }

    /// How many times the service asked what is on top since `answer`.
    pub fn asked() -> u32 {
        ASKED.get()
    }
}

impl KeyRoutine for FakeRoutine {
    fn address() -> u32 {
        ROUTINE
    }

    fn on_top<C: CoreApi>(_core: &C) -> OnTop {
        ASKED.set(ASKED.get() + 1);
        match TOP.get() {
            Some(page) => OnTop::Page(page),
            None if QUESTION.get() => OnTop::Question,
            None if MAIN_PAGE.get() => OnTop::Main,
            None => OnTop::Other,
        }
    }

    fn key_down<C: CoreApi>(_core: &C, id: u32) -> bool {
        DOWN.with_borrow(|down| down.contains(&id))
    }

    fn mode() -> &'static Shared<KeyMode> {
        MODE.with(|m| *m)
    }
}

/// The owner of the tests.
pub type Owner = Shortcuts<FakeRoutine>;

/// The shared table `key_subscribers` as `core/input` describes it: one column of routine pointers, read in the UI task, null when vacant.
pub fn table() -> TableDesc {
    TableDesc::new(name_hash(TABLE), ROWS, FIRST, Readers::UI, 1, 0, &[4]).unwrap()
}

/// A core whose image has the table.
pub fn core_with_table() -> FakeCore {
    let core = FakeCore::new();
    core.set_tables(&[table()], 0);
    core
}

/// The loaded modules as the runtime core answers for them (`CoreApi::actions`, `bindings`, `action`, `fire`): each module's actions with their default keys, listed in module load
/// order (a module loaded anew is the newest, whatever its record). A load or an unload moves the revision, as the directory does.
#[derive(Default)]
pub struct Modules {
    loaded: Vec<(u8, Vec<Act>)>,
    revision: u32,
}

/// An action of a module: its id and label, the page it is for (`None`: global) and its default keys (hold, press or key group).
#[derive(Clone)]
pub struct Act {
    name: String,
    scope: Option<&'static str>,
    keys: Vec<(u32, u32)>,
    layer: u8,
}

/// An action no keys are bound to.
pub fn unbound(name: &str) -> Act {
    Act {
        name: name.to_string(),
        scope: None,
        keys: vec![],
        layer: 0,
    }
}

/// An action bound to `hold` + `press`.
pub fn act(name: &str, hold: u32, press: u32) -> Act {
    unbound(name).also(hold, press)
}

impl Act {
    /// One more default binding of the action.
    pub fn also(mut self, hold: u32, press: u32) -> Act {
        self.keys.push((hold, press));
        self
    }

    /// The keys are the user's choice, decided by `layer`.
    pub fn chosen(mut self, layer: u8) -> Act {
        self.layer = layer;
        self
    }

    /// The action is for the page whose id is `page`.
    pub fn on_page(mut self, page: &'static str) -> Act {
        self.scope = Some(page);
        self
    }
}

/// The target of the action `name` of module `owner` (the fake gives a module its record + 1 as its id).
pub fn target(owner: u8, name: &str) -> TargetId {
    TargetId::new(u32::from(owner), name_hash(name))
}

impl Modules {
    /// The module `owner` is loaded (a new load of its record) with these actions.
    pub fn load(&mut self, core: &FakeCore, owner: u8, acts: &[Act]) {
        core.load_module(owner, b"test/module");
        self.loaded.retain(|(id, _)| *id != owner);
        self.loaded.push((owner, acts.to_vec()));
        self.publish(core);
    }

    /// The module `owner` is gone.
    pub fn unload(&mut self, core: &FakeCore, owner: u8) {
        core.unload_module(owner);
        self.loaded.retain(|(id, _)| *id != owner);
        self.publish(core);
    }

    /// Move the revision and serve what is loaded now.
    pub fn publish(&mut self, core: &FakeCore) {
        self.revision += 1;
        let (mut actions, mut bindings) = (vec![], vec![]);
        for &(id, ref acts) in &self.loaded {
            for a in acts {
                let mut label = ActionRow::EMPTY.label;
                label[..a.name.len()].copy_from_slice(a.name.as_bytes());
                actions.push(ActionRow {
                    target: target(id, &a.name),
                    owner: owner(id),
                    group: a.keys.iter().any(|&(_, press)| press > KEY_GROUP_BASE),
                    no_group: no_group(core, &a.keys),
                    scope: a.scope.map_or(0, name_hash),
                    label,
                });
                for &(hold, press) in &a.keys {
                    let (h, p) = ((hold as u16).to_be_bytes(), (press as u16).to_be_bytes());
                    bindings.push((
                        SourceKind::KEY.0,
                        BindingRow {
                            source: [h[0], h[1], p[0], p[1]],
                            target: target(id, &a.name),
                            owner: owner(id),
                            layer: a.layer,
                        },
                    ));
                }
            }
        }
        core.set_actions(&actions);
        core.set_bindings(self.revision, &bindings, None);
    }
}

/// Whether `keys` have key groups and the device of `core` has none of them.
fn no_group(core: &FakeCore, keys: &[(u32, u32)]) -> bool {
    let device = DeviceProfile::by_id(core.device);
    let mut groups = keys.iter().map(|k| k.1).filter(|&p| p > KEY_GROUP_BASE);
    groups.clone().next().is_some()
        && !groups.any(|p| device.and_then(|d| d.key_group(p)).is_some())
}

/// A core of a device, and a key event over it.
pub mod session {
    use super::Owner;
    use dkrt_abi::platform::DeviceProfile;
    use dkrt_abi::provider::Ticker;
    use dkrt_abi::service::tick_phase;
    use dkrt_svc_shortcuts::chords::KeyFlags;
    use dkrt_svc_shortcuts::shortcuts::Verdict;
    use dkrt_test_support::FakeCore;

    /// A core of the device `p`.
    pub fn core(p: &DeviceProfile) -> FakeCore {
        let mut core = FakeCore::new();
        core.device = p.id;
        core
    }

    /// The UI pass of the early phase.
    pub fn tick(s: &mut Owner, core: &FakeCore) {
        Ticker::tick(s, core, tick_phase::EARLY);
    }

    /// One key event and the UI pass after it.
    pub fn key(s: &mut Owner, p: &DeviceProfile, core: &FakeCore, key: u32, flags: u32) -> Verdict {
        let fw = if flags & KeyFlags::RELEASE != 0 {
            0
        } else {
            1 << p.key_flags.press
        };
        let v = s.dispatch(core, p.key_code(key), fw);
        tick(s, core);
        v
    }
}

/// `dk_shortcuts_capture` as the module whose page is on top makes it (no module when no page is).
pub fn capture(s: &mut Owner, core: &FakeCore, owner: u8, name: &str) -> Result<(), Status> {
    core.source.set(TOP.get().map_or(0, |page| page.owner()));
    s.capture_by_module(core, target(owner, name))
}

/// What the capture is now, as its module reads it with `dk_shortcuts_capture_result`, and what it is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taken {
    pub phase: u8,
    pub owner: u8,
    pub action: u32,
    pub hold: u16,
    pub press_first: u16,
    pub press_count: u8,
    pub inactive: bool,
    pub clash: bool,
    pub source: [u8; 4],
}

pub fn taken(s: &Owner, core: &FakeCore) -> Taken {
    let target = s.chords().capture().target();
    // the module that started it asks
    core.source
        .set(s.chords().capture().owner().unwrap_or_default());
    let mut out = CaptureResult {
        size: core::mem::size_of::<CaptureResult>() as u32,
        phase: 0xff,
        flags: 0,
        press_count: 0,
        pad: 0,
        hold: 0,
        press: 0,
        source: [0; 4],
        stock_name: [0; 16],
    };
    unsafe { s.capture_into(core, &mut out) }.unwrap();
    Taken {
        phase: out.phase,
        owner: target.map_or(0, |t| t.owner),
        action: target.map_or(0, |t| t.target.item.0),
        hold: out.hold,
        press_first: out.press,
        press_count: out.press_count,
        inactive: out.flags & CAPTURE_INACTIVE != 0,
        clash: out.flags & CAPTURE_CLASH != 0,
        source: out.source,
    }
}

/// The list as `dk_shortcuts_list` gives it.
pub fn entries(s: &Owner, core: &FakeCore) -> Vec<Entry> {
    let empty = Entry {
        size: core::mem::size_of::<Entry>() as u32,
        module: 0,
        action: 0,
        hold: 0,
        press: 0,
        press_count: 0,
        marks: 0,
        pad: [0; 2],
        label: [0; 24],
        module_name: [0; 32],
    };
    let mut out = vec![empty; dkrt_sdk::limits::SHORTCUT_ACTIONS];
    let n = unsafe { s.list_into(core, 0, out.as_mut_ptr(), out.len() as u32) }.unwrap();
    out.truncate(n);
    out
}
