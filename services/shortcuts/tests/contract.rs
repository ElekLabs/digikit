//! The service contract suite (`dkrt_test_support::contract`) for the shortcuts service on every profile. The modules stand for the shared fixture `tests/fixtures/modules/shortcut-demo`:
//! each declares one action and its default keys in the const tables of its image (the suite's `init` puts the exports of the module's selection index in the fake core, and the
//! tables, their strings and the entry of the action sit in the fake image). The service owns no record kind: the suite drives `attach` and `detach`.
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::profiles::ALL;

use dkrt_test_support::contract::{Dsp, Fixture, Init, Module, Rows};
use dkrt_test_support::{provider_contract, subject, FakeCore, Recipe, RowBuilder};

mod support;
use support::declared::{binding, exports_in, lay_out_in, trigger, Image};

// the core imports (`dkc_*`) of the service file, as host functions (this test links no runtime)
#[path = "../../../runtime/core/test-support/stubs/core_imports.rs"]
mod stubs;

// the service file's source: its `service!` call is the one place that lists the parts
#[path = "../dks/src/lib.rs"]
pub mod file;
pub use file::DK_SVC_OWNER;

/// The owner over the support's fake routine: the contract compares fresh starts, and the address of a real host function (the file's key routine) is a different word in every process.
/// That `file::Owner` subscribes `dk_shortcuts_key` is checked in `file.rs`.
type Shortcuts = support::Owner;

/// The parts the file adopts, read from the row its `service!` call declares.
struct ShortcutsRecipe;

impl Recipe for ShortcutsRecipe {
    type P = Shortcuts;
    const NAME: &'static str = "shortcuts";
    fn parts(b: RowBuilder<Shortcuts>) -> RowBuilder<Shortcuts> {
        use dkrt_abi::provider::{
            check, PartLookup, DESCRIBE_NEWEST, DSP_NEWEST, PART_DESCRIBE, PART_DSP, PART_QUERY,
            PART_RECORDS, PART_TICK, QUERY_NEWEST, RECORDS_NEWEST, TICK_NEWEST,
        };
        // SAFETY: the row is a static of this binary
        let row = unsafe { check(file::dk_svc_row(), 0..usize::MAX) }.expect("a valid row");
        let has = |tag, newest| matches!(row.part(tag, newest), PartLookup::Found { .. });
        // a part this recipe cannot build (the service does not implement it) must not be in the row
        assert!(
            !has(PART_DSP, DSP_NEWEST) && !has(PART_DESCRIBE, DESCRIBE_NEWEST),
            "the recipe has no mapping for a part of the row"
        );
        assert!(
            !has(PART_RECORDS, RECORDS_NEWEST),
            "the service has no record kind: it reads the tables of the module"
        );
        let b = if has(PART_TICK, TICK_NEWEST) {
            b.tick()
        } else {
            b
        };
        if has(PART_QUERY, QUERY_NEWEST) {
            b.query()
        } else {
            b
        }
    }
}

/// The logical keys of the fixtures: the generated numbers of `[keys] order` (sdk/decl), as `<dk/shared/keys.h>` has them.
use dkrt_sdk::keys::{NO, TRK, YES};

/// What a module declares: the place of its image in the fake memory (its own counts and strings), its selection index, the action `name`, the entry's offset and the key.
struct Declared {
    slot: u32,
    sel: u32,
    name: &'static str,
    at: u32,
    press: u32,
}

const A: Declared = Declared {
    slot: 0,
    sel: 0,
    name: "hint",
    at: 0x100,
    press: YES,
};
const B: Declared = Declared {
    slot: 1,
    sel: 1,
    name: "other",
    at: 0x200,
    press: NO,
};
/// The keys of `a` with another action.
const A2: Declared = Declared {
    slot: 3,
    sel: 0,
    name: "hint2",
    at: 0x300,
    press: YES,
};

impl Declared {
    // the module without records is loaded at base 0
    fn actions(&self) -> [support::declared::Act; 1] {
        [trigger(self.name, self.at)]
    }
    fn bindings(&self) -> [support::declared::Bind; 1] {
        [binding(
            self.name,
            self.at + 0x30,
            TRK as u8,
            self.press as u16,
        )]
    }
}

/// The image of the modules in the fake memory (a module without records attaches at base 0): the entries of the actions 0x40 bytes apart (`on`, `off`, `arg` of each), and the
/// tables, counts and strings of the three modules. All of it is there before the suite takes its first snapshot; `init` only sets the exports.
fn image(core: &mut FakeCore) {
    core.set_tables(&[support::table()], 0);
    // the entries name code of a 32-bit machine, which the contract never runs
    core.fake_module_code(0x7000..0x8000);
    {
        let mut mem = core.mem.borrow_mut();
        for (at, on, arg) in [
            (0x100u32, 0x7000u32, 0x10u32),
            (0x200, 0x7100, 0x20),
            (0x300, 0x7200, 0x30),
        ] {
            mem.insert(at, 40);
            mem.insert(at + 24, on);
            mem.insert(at + 28, on + 0x10);
            mem.insert(at + 36, arg);
        }
    }
    for m in [A, B, A2] {
        lay_out_in(core, &Image::at(0), m.slot, &m.actions(), &m.bindings());
    }
}

/// The module at selection index `sel` declares the action `name`: its exports.
fn declare(init: &mut Init, m: Declared) {
    exports_in(
        init.core,
        &Image::at(0),
        m.sel,
        m.slot,
        &m.actions(),
        &m.bindings(),
    );
}

fn a(init: &mut Init) {
    declare(init, A);
}
fn b(init: &mut Init) {
    declare(init, B);
}
fn a2(init: &mut Init) {
    declare(init, A2);
}
/// A record of a kind no service owns: the commit refuses it.
fn stray_record(init: &mut Init) {
    init.record(0x7fff, &[0; 8]);
}

/// The service's own view: the actions and the table of bindings: its size, and for each binding the owner, the keys, whether it is disabled, the action hash, the first four
/// characters of the label, the argument and the callbacks.
fn table(_core: &FakeCore) -> Vec<u32> {
    subject::<Shortcuts, _>(|s| {
        let t = s.bindings();
        let mut v = vec![s.actions().len() as u32, t.count() as u32];
        for i in 0..dkrt_svc_shortcuts::bindings::MAX_BINDINGS {
            if let Some(b) = t.get(i) {
                v.extend([
                    u32::from(b.owner),
                    u32::from(b.keys.hold()),
                    u32::from(b.keys.press().first()),
                    u32::from(b.keys.press().count()),
                    u32::from(b.disabled),
                    b.action,
                    u32::from_be_bytes([b.label[0], b.label[1], b.label[2], b.label[3]]),
                    b.on.map_or(0, |c| DevAddr::of_abi_addr(c.arg()).get()),
                    b.on.map_or(0, |c| c.address().get()),
                    b.off.map_or(0, |c| c.address().get()),
                ]);
            }
        }
        v
    })
}

fn module(sel: u32, init: fn(&mut Init)) -> Module {
    Module {
        sel,
        keys: KeysCopy::empty,
        groups: &[],
        init,
        dsp: Dsp::default(),
    }
}

fn fixture(device: u32) -> Fixture {
    Fixture {
        name: "shortcut-demo",
        device,
        service: 0,
        kinds: &[],
        image,
        state: table,
        a: module(0, a),
        b: module(1, b),
        a2: module(0, a2),
        enable: &[],
        parks_rows: false,
        kept: |_, _, _| false,
        parked: |_, _, _| false,
        kept_dsp: |_, _, _| false,
        rows: Rows::NONE,
        absent_rows: None,
        live: None,
        survives: None,
        stateless: false,
        salt_same: &[
            ("memory", "a shortcut writes no firmware memory"),
            ("dsp", "a shortcut has no DSP section"),
            ("settings", "a load writes no setting"),
        ],
        bad: module(2, stray_record),
        // none: the service has no `apply`, so no refusal comes after a write
        bad_late: None,
        rules: false,
        parked_knobs: None,
    }
}

#[test]
fn the_shortcuts_service_passes_the_contract_on_every_profile() {
    for p in ALL.iter() {
        provider_contract::<ShortcutsRecipe>(&fixture(p.id));
    }
}

/// The queued `on` and `off` calls only run in the UI pass: the file must adopt the tick part, and no records part.
#[test]
fn the_file_adopts_the_tick_and_query_parts_and_no_records_part() {
    use dkrt_abi::provider::{
        check, PartLookup, PART_QUERY, PART_RECORDS, PART_TICK, QUERY_NEWEST, RECORDS_NEWEST,
        TICK_NEWEST,
    };
    // SAFETY: the row is a static of this binary
    let row = unsafe { check(file::dk_svc_row(), 0..usize::MAX) }.expect("a valid row");
    for (tag, newest) in [(PART_TICK, TICK_NEWEST), (PART_QUERY, QUERY_NEWEST)] {
        assert!(
            matches!(row.part(tag, newest), PartLookup::Found { .. }),
            "part {tag}"
        );
    }
    assert!(!matches!(
        row.part(PART_RECORDS, RECORDS_NEWEST),
        PartLookup::Found { .. }
    ));
}
