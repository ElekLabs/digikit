//! The defaults the kit hooks read (`DKRT_FXP_DEFS`, `DKRT_FXP_IDS`): empty after an unload, and in the chain order of the rows.
mod fixture;
use core::ptr::addr_of;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::mem::FwMem;
use dkrt_abi::profiles::DT2;
use dkrt_svc_fx::image::{self};
use dkrt_test_support::contract::{locked, Lifecycle};
use dkrt_test_support::Provided;
#[allow(unused_imports)]
pub use fixture::file::{builder, DK_SVC_OWNER};
use fixture::probe::*;
use fixture::*;

/// The kit hooks read the default raw values of each effect row from `DKRT_FXP_DEFS`: after the unload of an effect the row's defaults are 0, not the defaults of the
/// effect that left (found by the contract suite: `remove` published the table before it cleared the defaults).
#[test]
fn an_unloaded_effect_leaves_no_defaults_in_the_table_of_the_kit_hooks() {
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    // the table's words as the firmware sees them: the halfwords the service wrote through the core
    let defs = || -> Vec<i32> {
        let at = DevAddr::of_static(addr_of!(image::DKRT_FXP_DEFS)).get();
        (0..64)
            .map(|i| unsafe { l.core.rd16(at + 2 * i) })
            .collect()
    };
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    assert!(
        defs().iter().any(|d| *d != 0),
        "the effect's defaults are in the table"
    );
    l.unload(0);
    assert!(
        defs().iter().all(|d| *d == 0),
        "the defaults of the unloaded effect are gone"
    );
}

/// The kit hooks seed a kit that holds no values of an effect from `DKRT_FXP_DEFS`, and match the stored effect ids with `DKRT_FXP_IDS`; both tables follow the chain order of
/// the rows, so after a reorder (the module that loaded second is now first) the ids and the defaults of the rows are swapped together. Host successor of the `swap` restart
/// of the `fx-kit-persist` device test.
#[test]
fn the_defaults_table_holds_the_defaults_of_each_row_in_chain_order_and_follows_a_reorder() {
    let _g = locked();
    let f = fixture(any_dsp_device());
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let ids = || -> Vec<i32> {
        let at = DevAddr::of_static(addr_of!(image::DKRT_FXP_IDS)).get();
        (0..3).map(|i| unsafe { l.core.rd16(at + 2 * i) }).collect()
    };
    let defs = || -> Vec<i32> {
        let at = DevAddr::of_static(addr_of!(image::DKRT_FXP_DEFS)).get();
        (0..24)
            .map(|i| unsafe { l.core.rd16(at + 2 * i) })
            .collect()
    };
    // module A: GAIN 0.5 (0x3200), MIX default 127 (0x7f00); module B: GAIN 0.25 (0x1900), MIX 64 (0x4000); the other words hold no knob
    let row = |gain, mix| [gain, 0, 0, 0, 0, 0, 0, mix];
    let a = row(0x3200, 0x7f00);
    let b = row(0x1900, 0x4000);
    let table = |first: [i32; 8], second: [i32; 8]| {
        let mut t = first.to_vec();
        t.extend(second);
        t.extend([0; 8]);
        t
    };
    let near = |got: Vec<i32>, want: Vec<i32>| {
        assert_eq!(got.len(), want.len());
        for (i, (g, w)) in got.iter().zip(&want).enumerate() {
            assert!((g - w).abs() <= 1, "word {i}: {g:#x} against {w:#x}");
        }
    };
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    assert_eq!(l.load(1, &f.b), dkrt_sdk::OK);
    assert_eq!(
        ids(),
        [ID_A as i32, ID_B as i32, 0],
        "A then B, no third row"
    );
    near(defs(), table(a, b));
    l.unload(1);
    l.unload(0);
    assert_eq!(ids(), [0, 0, 0]);
    assert_eq!(l.load(0, &f.b), dkrt_sdk::OK);
    assert_eq!(l.load(1, &f.a), dkrt_sdk::OK);
    assert_eq!(ids(), [ID_B as i32, ID_A as i32, 0], "B then A");
    near(defs(), table(b, a));
    l.unload(1);
    l.unload(0);
}
