//! The service contract suite (`dkrt_test_support::contract`) for the shortcuts service on every profile. The service does nothing at a module's attach or detach (it reads the core's
//! lists when their revision moves, `tests/derived_table.rs`) and owns no record kind, so it keeps nothing for a consumer.
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::profiles::ALL;
use dkrt_test_support::contract::Work;

use dkrt_test_support::contract::{Dsp, Fixture, Init, Module, Rows};
use dkrt_test_support::{provider_contract, subject, FakeCore, Recipe, RowBuilder};

mod support;

// the core imports (`dkc_*`) of the service file, as host functions (this test links no runtime)
#[path = "../../../runtime/core/test-support/stubs/core_imports.rs"]
mod stubs;

// the service file's source: its `service!` call is the one place that lists the parts
#[path = "../dks/src/lib.rs"]
pub mod file;
pub use file::{glue, DK_SVC_OWNER};

/// The owner over the support's fake routine: the contract compares fresh starts, and the address of a real host function (the file's key routine) is a different word in every process.
/// That `file::Owner` subscribes `dk_shortcuts_key` is checked in `file.rs`.
type Shortcuts = support::Owner;

/// The parts the file adopts, read from the row its `service!` call declares.
struct ShortcutsRecipe;

impl Recipe for ShortcutsRecipe {
    type P = Shortcuts;
    const WORK: Work = Work::Nothing(
        "it starts no load or save: a binding change is stored by the core in the call",
    );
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
        assert!(
            !has(PART_QUERY, QUERY_NEWEST),
            "the service has no query: a module reads it through its calls"
        );
        if has(PART_TICK, TICK_NEWEST) {
            b.tick()
        } else {
            b
        }
    }
}

/// The image of the modules: the service's row goes to the shared table.
fn image(core: &mut FakeCore) {
    core.set_tables(&[support::table()], 0);
}

fn nothing(_init: &mut Init) {}

/// A record of a kind no service owns: the commit refuses it.
fn stray_record(init: &mut Init) {
    init.record(0x7fff, &[0; 8]);
}

/// The service's own view: how many bindings its table holds.
fn table(_core: &FakeCore) -> Vec<u32> {
    subject::<Shortcuts, _>(|s| vec![s.bindings().count() as u32])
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
        a: module(0, nothing),
        b: module(1, nothing),
        a2: module(0, nothing),
        enable: &[],
        parks_rows: false,
        kept: |_, _, _| false,
        parked: |_, _, _| false,
        kept_dsp: |_, _, _| false,
        rows: Rows::NONE,
        absent_rows: None,
        live: None,
        survives: None,
        stateless: true,
        salt_same: &[
            ("memory", "a shortcut writes no firmware memory"),
            ("dsp", "a shortcut has no DSP section"),
            ("settings", "a load writes no setting"),
            (
                "state",
                "a load changes nothing of the service: the core lists what the modules declare",
            ),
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

/// The queued `on` and `off` calls only run in the UI pass: the file must adopt the tick part, and no query or records part.
#[test]
fn the_file_adopts_the_tick_part_alone() {
    use dkrt_abi::provider::{
        check, PartLookup, PART_QUERY, PART_RECORDS, PART_TICK, QUERY_NEWEST, RECORDS_NEWEST,
        TICK_NEWEST,
    };
    // SAFETY: the row is a static of this binary
    let row = unsafe { check(file::dk_svc_row(), 0..usize::MAX) }.expect("a valid row");
    assert!(matches!(
        row.part(PART_TICK, TICK_NEWEST),
        PartLookup::Found { .. }
    ));
    for (tag, newest) in [(PART_QUERY, QUERY_NEWEST), (PART_RECORDS, RECORDS_NEWEST)] {
        assert!(
            !matches!(row.part(tag, newest), PartLookup::Found { .. }),
            "part {tag}"
        );
    }
}
