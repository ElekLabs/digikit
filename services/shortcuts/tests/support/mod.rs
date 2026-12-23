#![allow(dead_code)] // each test file uses some of it
//! Shared by the test files of the service: the owner over a routine address that names no code, and a core whose image has the shared table `key_subscribers`.
use core::cell::Cell;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::name_hash;
use dkrt_sdk::module_owner::ModuleOwner;
use dkrt_svc_shortcuts::page::TopPage;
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
    static ASKED: Cell<u32> = const { Cell::new(0) };
}

impl FakeRoutine {
    /// Core/ui answers with `page` (None: no module page is on top) from now on, and the count of questions starts again.
    pub fn answer(page: Option<TopPage>) {
        TOP.set(page);
        ASKED.set(0);
    }

    /// How many times the service asked core/ui since `answer`.
    pub fn asked() -> u32 {
        ASKED.get()
    }
}

impl KeyRoutine for FakeRoutine {
    fn address() -> u32 {
        ROUTINE
    }

    fn top_page<C: CoreApi>(_core: &C) -> Option<TopPage> {
        ASKED.set(ASKED.get() + 1);
        TOP.get()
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

/// The tables a content module declares, as the loader keeps its exports (the header table) and as its loaded image holds them: the exports, the two tables with their count words,
/// and the strings the entries point to (absolute pointers). What `ModuleTables` reads. Set up on a `FakeCore` by [`header`].
pub mod declared {
    use dkheader::{name_hash, tag};
    use dkrt_sdk::shortcuts::{
        ACTION_DEF_ARG, ACTION_DEF_ID, ACTION_DEF_KIND, ACTION_DEF_LABEL, ACTION_DEF_MAX,
        ACTION_DEF_MIN, ACTION_DEF_OFF, ACTION_DEF_ON, ACTION_DEF_SCOPE, BINDING_DEF_KEY_HOLD,
        BINDING_DEF_KEY_PRESS, BINDING_DEF_SOURCE, BINDING_DEF_TARGET,
    };
    use dkrt_test_support::FakeCore;

    /// Where the module's image is loaded.
    pub const BASE: u32 = 0x4000;
    /// The bytes of the module's image and bss from `BASE`: they hold the entries, the count words and the strings below, and the callbacks the tests give.
    pub const SIZE: u32 = 0x5_0000;
    /// Image offset of the count words of the module at selection index 0 (0x10 bytes for each index) and of the strings (0x400 bytes for each index): far from the tables.
    const COUNTS: u32 = 0x4_0000;
    const STRINGS: u32 = 0x4_1000;

    /// An action of a module: the text of its id and label, the offset of its entry in the image, its kind and its range.
    #[derive(Clone)]
    pub struct Act {
        pub id: String,
        pub label: String,
        pub at: u32,
        pub kind: u32,
        pub min: i32,
        pub max: i32,
        /// The text of the page id the action is for; `None`: global.
        pub scope: Option<String>,
    }

    /// A default key binding of a module: the text of the action it names, the offset of its entry, the hold key and the press key or group.
    #[derive(Clone)]
    pub struct Bind {
        pub action: String,
        pub at: u32,
        pub hold: u16,
        pub press: u16,
    }

    /// How the module is laid out: where it is loaded, the stride of each table (the `size` of its entries), the offset of the count words from a word boundary (2: only
    /// 2-byte aligned, as in real modules), and whether it has exports other than the tables.
    #[derive(Clone)]
    pub struct Image {
        pub base: u32,
        pub action_stride: u32,
        pub binding_stride: u32,
        pub count_skew: u32,
        pub other_exports: bool,
    }

    impl Image {
        /// A module loaded at `base` with version 1 entries, aligned counts and other exports.
        pub fn at(base: u32) -> Image {
            Image {
                base,
                action_stride: 40,
                binding_stride: 16,
                count_skew: 0,
                other_exports: true,
            }
        }
    }

    /// The hash of an action id.
    pub fn id(name: &str) -> u32 {
        name_hash(name)
    }

    /// A trigger action whose entry is at image offset `at`.
    pub fn trigger(name: &str, at: u32) -> Act {
        Act {
            id: name.to_string(),
            label: name.to_uppercase(),
            at,
            kind: 1,
            min: 0,
            max: 0,
            scope: None,
        }
    }

    /// The action `act`, for the page whose id is `page`.
    pub fn scoped(act: Act, page: &str) -> Act {
        Act {
            scope: Some(page.to_string()),
            ..act
        }
    }

    /// A value action.
    pub fn value(name: &str, at: u32, min: i32, max: i32) -> Act {
        Act {
            kind: 2,
            min,
            max,
            ..trigger(name, at)
        }
    }

    /// A default key binding of `action`.
    pub fn binding(action: &str, at: u32, hold: u8, press: u16) -> Bind {
        Bind {
            action: action.to_string(),
            at,
            hold: u16::from(hold),
            press,
        }
    }

    /// The bytes `bytes` at `a`, one by one into the word map of the fake memory (no record of a call).
    pub fn put(core: &FakeCore, a: u32, bytes: &[u8]) {
        let mut mem = core.mem.borrow_mut();
        for (i, b) in bytes.iter().enumerate() {
            let a = a + i as u32;
            let shift = 8 * (3 - (a & 3));
            let w = mem.entry(a & !3).or_insert(0);
            *w = (*w & !(0xff << shift)) | (u32::from(*b) << shift);
        }
    }

    /// The big-endian word `v` at `a`, which need not be aligned.
    pub fn put32(core: &FakeCore, a: u32, v: u32) {
        put(core, a, &v.to_be_bytes());
    }

    /// The module at selection index `sel` is laid out as `Image::at(BASE)` says.
    pub fn header(core: &FakeCore, sel: u32, actions: &[Act], bindings: &[Bind]) {
        header_in(core, &Image::at(BASE), sel, actions, bindings);
    }

    /// The module at selection index `sel`, loaded as `image` says, has these tables: its image holds them ([`lay_out_in`]) and its header table lists the exports ([`exports_in`]).
    pub fn header_in(core: &FakeCore, image: &Image, sel: u32, actions: &[Act], bindings: &[Bind]) {
        lay_out_in(core, image, sel, actions, bindings);
        exports_in(core, image, sel, sel, actions, bindings);
    }

    /// The image of a module, in the fake memory: the count words, the entries and the strings of the tables, in the place `slot` (each slot has its own counts and strings, so the
    /// images of several modules sit in one memory). The entries of a table follow the first one's offset at the table's stride.
    pub fn lay_out_in(
        core: &FakeCore,
        image: &Image,
        slot: u32,
        actions: &[Act],
        bindings: &[Bind],
    ) {
        let base = image.base;
        let sel = slot;
        let mut text = base + STRINGS + 0x400 * sel;
        let mut string = |s: &str| {
            let at = text;
            put(core, at, s.as_bytes());
            put(core, at + s.len() as u32, &[0]);
            text += s.len() as u32 + 1;
            at
        };
        let counts = COUNTS + 0x10 * sel + image.count_skew;
        if let Some(first) = actions.first() {
            for (i, a) in actions.iter().enumerate() {
                let at = base + first.at + image.action_stride * i as u32;
                put32(core, at, image.action_stride);
                put32(core, at + ACTION_DEF_ID, string(&a.id));
                put32(core, at + ACTION_DEF_LABEL, string(&a.label));
                put32(core, at + ACTION_DEF_KIND, a.kind);
                put32(core, at + ACTION_DEF_MIN, a.min as u32);
                put32(core, at + ACTION_DEF_MAX, a.max as u32);
                if let Some(page) = &a.scope {
                    put32(core, at + ACTION_DEF_SCOPE, string(page));
                }
            }
            put32(core, base + counts, actions.len() as u32);
        }
        if let Some(first) = bindings.first() {
            for (i, b) in bindings.iter().enumerate() {
                let at = base + first.at + image.binding_stride * i as u32;
                put32(core, at, image.binding_stride);
                put32(core, at + BINDING_DEF_TARGET, string(&b.action));
                put32(core, at + BINDING_DEF_SOURCE, 1 << 24);
                put(core, at + BINDING_DEF_KEY_HOLD, &b.hold.to_be_bytes());
                put(core, at + BINDING_DEF_KEY_PRESS, &b.press.to_be_bytes());
            }
            put32(core, base + counts + 8, bindings.len() as u32);
        }
    }

    /// The header table of the module at selection index `sel`, whose image is laid out in `slot`: its exports. A table without entries has no export.
    pub fn exports_in(
        core: &FakeCore,
        image: &Image,
        sel: u32,
        slot: u32,
        actions: &[Act],
        bindings: &[Bind],
    ) {
        let counts = COUNTS + 0x10 * slot + image.count_skew;
        let mut exports: Vec<(u32, u32)> = vec![];
        if image.other_exports {
            exports.push((name_hash("dk_other_export"), 0x10));
        }
        if let Some(first) = actions.first() {
            exports.push((name_hash("dk_module_actions"), first.at));
            exports.push((name_hash("dk_module_actions_count"), counts));
        }
        if let Some(first) = bindings.first() {
            exports.push((name_hash("dk_module_bindings"), first.at));
            exports.push((name_hash("dk_module_bindings_count"), counts + 8));
        }
        if image.other_exports {
            exports.push((name_hash("dk_other_export_2"), 0x20));
        }
        if !exports.is_empty() {
            let bytes: Vec<u8> = exports
                .iter()
                .flat_map(|(hash, offset)| [hash.to_be_bytes(), offset.to_be_bytes()].concat())
                .collect();
            core.set_header_items(sel, tag::EXPORTS, exports.len(), &bytes);
        }
    }

    /// The module's `dk_action_def` at image offset `at`: `size`, and the words of `on`, `off` and `arg` (a field past `size` is not written).
    pub fn entry(core: &FakeCore, at: u32, size: u32, on: u32, off: u32, arg: u32) {
        let mut mem = core.mem.borrow_mut();
        let def = BASE + at;
        mem.insert(def, size);
        for (field, word) in [
            (ACTION_DEF_ON, on),
            (ACTION_DEF_OFF, off),
            (ACTION_DEF_ARG, arg),
        ] {
            mem.insert(def + field, word);
        }
    }
}

/// A core of a device with two modules loaded, a module that attaches, and a key event over it: what the tests of the service over the tables of a module share.
pub mod session {
    use super::declared::{BASE, SIZE};
    use super::Owner;
    use dkrt_abi::platform::DeviceProfile;
    use dkrt_abi::provider::{Consumer, ConsumerId, Provider, Ticker};
    use dkrt_abi::service::tick_phase;
    use dkrt_svc_shortcuts::chords::KeyFlags;
    use dkrt_svc_shortcuts::shortcuts::Verdict;
    use dkrt_test_support::FakeCore;

    /// A core of the device `p` with the modules 1 and 2 loaded; its callbacks are addresses of a 32-bit machine, so the core records their calls and runs nothing.
    pub fn core(p: &DeviceProfile) -> FakeCore {
        let mut core = FakeCore::new();
        core.device = p.id;
        core.load_module(1, b"mod/one");
        core.load_module(2, b"mod/two");
        core.fake_module_code(0x7000..0x8000);
        core
    }

    /// The module `owner`, whose header table is the one of selection index `sel`, attaches.
    pub fn attach(s: &mut Owner, core: &FakeCore, sel: u32, owner: u8) -> Result<(), i32> {
        core.boot_index.set(sel);
        // a damaged module is refused without a read outside its image
        core.forbid_reads_outside(BASE, SIZE);
        // SAFETY: no records
        let c =
            unsafe { Consumer::of_section(ConsumerId::new(owner), core::ptr::null(), BASE, SIZE) };
        let r = Provider::attach(s, core, &c);
        core.boot_index.set(u32::MAX);
        r
    }

    pub fn detach(s: &mut Owner, core: &FakeCore, owner: u8) {
        Provider::detach(s, core, ConsumerId::new(owner));
    }

    /// One key event and the UI pass after it.
    pub fn key(s: &mut Owner, p: &DeviceProfile, core: &FakeCore, key: u32, flags: u32) -> Verdict {
        let fw = if flags & KeyFlags::RELEASE != 0 {
            0
        } else {
            1 << p.key_flags.press
        };
        let v = s.dispatch(core, p.key_code(key), fw);
        Ticker::tick(s, core, tick_phase::EARLY);
        v
    }
}
