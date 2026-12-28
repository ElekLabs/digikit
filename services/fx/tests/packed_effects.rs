//! The contract of every module with an effect table, over its packed file (docs/design/parameter-table.md section 5): on each device it targets the entries decode as the
//! system package gives them, carry the ids of the committed list and load through the commit; a second load gives the same state. The modules are found by convention
//! (`dkrt_test_support::declared_modules`), so a new one needs no test. An artifact test (`tools/nx/cargo.mjs`, `ARTIFACT_TESTS`): it reads `dist/`.
mod fixture;
use core::cell::RefCell;
use dkrt_abi::profiles::{DN2, DT2};
use dkrt_service_suite::a_knob_is_set_by_name;
use dkrt_test_support::contract::{locked, Dsp, Init, Lifecycle, Module};
use dkrt_test_support::declared_modules::{modules_declaring, DeclaredModule, PackedTables};
use dkrt_test_support::{DeclaredFake, Provided};
#[allow(unused_imports)]
pub use fixture::file::DK_SVC_OWNER;
use fixture::probe::*;
use fixture::*;

thread_local! {
    /// The entries `from_file` gives the module that loads: an `init` of the suite is a plain function.
    static DECLARED: RefCell<DeclaredFake> = RefCell::new(DeclaredFake::default());
}

fn from_file(i: &mut Init) {
    let owner = i.rec as u8 + 1;
    let declared = DECLARED.with_borrow(Clone::clone);
    i.core.declared.borrow_mut().insert(owner, declared);
}

/// The module under the keys of the example effects: one, two or four.
fn module_of(effects: usize) -> Module {
    let keys = match effects {
        1 => keys_a,
        2 => keys_two,
        4 => keys_four,
        n => panic!("a keys table of {n} effects is not written yet"),
    };
    Module {
        dsp: Dsp {
            fxs: effects as u32,
            salt: 1,
            ..Dsp::default()
        },
        ..module(0, keys, from_file, 1)
    }
}

/// Where a packed module's image is taken to lie: the base of the contract suite's modules.
const PLACED_AT: u32 = 0x4000;

/// The entries of the packed file of `found` for `device`, as the device decodes them; their ids are those of the committed list.
fn declared(found: &DeclaredModule, device: &str) -> DeclaredFake {
    let declared = PackedTables::read(found, device, PLACED_AT).declared(PLACED_AT);
    let ids: Vec<u32> = declared.effects.iter().map(|e| e.id).collect();
    let committed: Vec<u32> = found.ids.iter().map(|id| dkheader::name_hash(id)).collect();
    assert_eq!(
        ids, committed,
        "{} on {device}: the committed id list",
        found.leaf
    );
    declared
}

/// The knob of a real module, by the names its author gave: what `dk_param_find`, `set` and `get` do over `Parameters`.
#[test]
fn the_gain_knob_of_the_packed_effect_is_set_by_name() {
    for (device, profile) in [("dt2", DT2), ("dn2", DN2)] {
        let found = modules_declaring("effect")
            .into_iter()
            .find(|m| m.leaf == "dyn-fx-gain")
            .expect("test/dyn-fx-gain declares an effect");
        DECLARED.set(declared(&found, device));
        let _g = locked();
        let f = fixture(profile.id);
        let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
        assert_eq!(l.load(0, &module_of(1)), dkrt_sdk::OK, "{device}");
        a_knob_is_set_by_name::<FxRecipe>(&l, profile.id, "test/dyn-fx-gain", "gain", 0x1234);
    }
}

#[test]
fn every_module_with_an_effect_table_loads_from_its_packed_file() {
    let modules = modules_declaring("effect");
    assert!(!modules.is_empty(), "test/declared-effect has a table");
    for found in &modules {
        for device in found.devices.iter().filter(|d| *d != "st") {
            let what = format!("{} on {device}", found.leaf);
            let id = match device.as_str() {
                "dt2" => DT2.id,
                "dn2" => DN2.id,
                other => panic!("{what}: no profile for {other}"),
            };
            DECLARED.set(declared(found, device));

            let _g = locked();
            let f = Box::leak(Box::new(fixture(id)));
            let l = Lifecycle::<Provided<FxRecipe>>::new(f);
            pass(&l);
            let start = l.snapshot();
            let effect = module_of(found.ids.len());
            assert_eq!(l.load(0, &effect), dkrt_sdk::OK, "{what}: the load");
            pass(&l);
            let loaded = l.snapshot();
            assert_ne!(loaded.diff(&start), "", "{what}: the load wrote rows");
            l.unload(0);
            pass(&l);
            assert_eq!(l.load(0, &effect), dkrt_sdk::OK, "{what}: a second load");
            pass(&l);
            assert_eq!(l.snapshot().diff(&loaded), "", "{what}: the same again");
            l.unload(0);
        }
    }
}
