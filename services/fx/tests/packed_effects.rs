//! The contract of every module with an effect table, over its packed file (docs/design/parameter-table.md section 5): on each device it targets the tables are read, pass
//! the check, hold the ids of the committed list and load through the commit; a second load gives the same state. The modules are found by convention
//! (`dkrt_test_support::declared_modules`), so a new one needs no test. An artifact test (`tools/nx/cargo.mjs`, `ARTIFACT_TESTS`): it reads `dist/`.
mod fixture;
use core::cell::RefCell;
use core::ptr::NonNull;
use dkrt_abi::profiles::{DN2, DT2};
use dkrt_test_support::contract::{locked, Dsp, Init, Lifecycle, Module};
use dkrt_test_support::declared_modules::{modules_declaring, PackedTables};
use dkrt_test_support::Provided;
#[allow(unused_imports)]
pub use fixture::file::{builder, DK_SVC_OWNER};
use fixture::probe::*;
use fixture::*;
use module_tables::{check, DeclaredModule, TableKind};

thread_local! {
    /// The tables `from_file` gives the module that loads: an `init` of the suite is a plain function.
    static TABLES: RefCell<(Vec<u8>, Vec<u8>)> = const { RefCell::new((Vec::new(), Vec::new())) };
}

fn from_file(i: &mut Init) {
    TABLES.with_borrow(|(image, exports)| i.declare(image.clone(), exports.clone()));
}

/// The ids of the effects in table order, judged as the device judges them.
fn effect_ids(tables: &mut PackedTables) -> Vec<String> {
    let len = tables.image.len() as u32;
    let image = NonNull::new(tables.image.as_mut_ptr()).unwrap();
    // SAFETY: `tables` holds the image for as long as the view is read
    let module = unsafe { DeclaredModule::placed(image, Init::BASE, len, &tables.exports) };
    let declaration = module.declaration().expect("the tables read");
    check(&declaration).expect("the declaration passes");
    (0..declaration.count(TableKind::Effects))
        .map(|i| {
            let id = declaration.effect(i).unwrap().identity().id();
            String::from_utf8(id.to_vec()).unwrap()
        })
        .collect()
}

/// The module under the keys of the example effects: one, or four.
fn module_of(effects: usize) -> Module {
    let keys = match effects {
        1 => keys_a,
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
            let mut tables = PackedTables::read(found, device, Init::BASE);
            assert_eq!(
                effect_ids(&mut tables),
                found.ids,
                "{what}: the committed id list"
            );
            TABLES.set((tables.image, tables.exports));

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
