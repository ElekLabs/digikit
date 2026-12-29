//! What a refused load leaves behind: no cell, no page row, no knob row, and the state as it was.
mod fixture;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::profiles::{ALL, DT2};
use dkrt_test_support::contract::{locked, Dsp, Init, Lifecycle, Module};
use dkrt_test_support::Provided;
#[allow(unused_imports)]
pub use fixture::file::DK_SVC_OWNER;
use fixture::probe::*;
use fixture::*;

/// A module whose send effects find fewer cells than they need is refused (`E_PLAN_FIT`, and one error log entry names the send slots), and the refusal leaves the service's state, the link and the rows as they were; with
/// room made, the same module loads.
#[test]
fn a_send_effect_without_a_free_cell_refuses_the_load_and_changes_nothing() {
    let _g = locked();
    let f = fixture(
        ALL.iter()
            .find(|p| p.dyn_types > 0)
            .expect("a device with a DSP")
            .id,
    );
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let sends = |sel, n: u32, init: fn(&mut Init)| Module {
        dsp: Dsp {
            fxs: n,
            salt: 1,
            ..Dsp::default()
        },
        ..module(sel, keys_two, init, 1)
    };
    // two cells in the image: the first module fills them
    assert_eq!(l.load(0, &sends(3, 2, two_send_effects)), dkrt_sdk::OK);
    let (view, wire_before) = (state(&l.core), l.core.link.borrow().t.words().len());
    // a second module that wants a cell
    let third = Module {
        dsp: Dsp {
            fxs: 1,
            salt: 3,
            ..Dsp::default()
        },
        ..module(1, keys_b, one_send_effect, 3)
    };
    assert_eq!(l.load(1, &third), dkrt_sdk::E_PLAN_FIT);
    let said: Vec<_> = l
        .core
        .calls()
        .iter()
        .filter_map(|c| match c {
            dkrt_test_support::ServiceCall::Log { kind, args, .. }
                if *kind == dkrt_sdk::logk::MOD_LOG =>
            {
                Some(args[..4].to_vec())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        said,
        [[0x6678_3a20, 0x6e6f_2073, 0x656e_6420, 0x736c_6f74]],
        "the refusal says `fx: no send slot`"
    );
    assert_eq!(state(&l.core), view, "cells, pages, owners and rows");
    // the image has 2 cells and the ledger of the test no limit: the question for a third books nothing
    assert_eq!(l.core.pool_claims.borrow().len(), 2);
    assert_eq!(
        l.core.link.borrow().t.words().len(),
        wire_before,
        "nothing went to the DSP"
    );
    // room is made: the module loads, and its effect has the cell
    l.unload(0);
    assert_eq!(l.load(1, &third), dkrt_sdk::OK);
    assert_eq!(sends_used(&l), 1);
    l.unload(1);
}

/// A module with two send effects of which the second finds no cell is refused whole: the first effect's cell, rows and page go back, so the state is the one before the load.
#[test]
fn a_module_whose_second_send_effect_is_refused_leaves_nothing_of_the_first() {
    let _g = locked();
    let f = fixture(
        ALL.iter()
            .find(|p| p.dyn_types > 0)
            .expect("a device with a DSP")
            .id,
    );
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let sends = |sel, keys: fn() -> KeysCopy, n: u32, init: fn(&mut Init), salt| Module {
        dsp: Dsp {
            fxs: n,
            salt,
            ..Dsp::default()
        },
        ..module(sel, keys, init, salt)
    };
    // one of the two cells is taken
    assert_eq!(
        l.load(0, &sends(0, keys_a, 1, one_send_effect, 1)),
        dkrt_sdk::OK
    );
    let view = state(&l.core);
    // the first effect of this module takes the other cell, the second finds none
    assert_eq!(
        l.load(1, &sends(3, keys_two, 2, two_send_effects, 3)),
        dkrt_sdk::E_PLAN_FIT
    );
    assert_eq!(state(&l.core), view, "cells, pages, owners and rows");
    assert_eq!(sends_used(&l), 1);
    l.unload(0);
}

/// The knob table of the image (its rows start at code 40) and a check that the knob rows of effect rows 1 and 2 are free: each can be leased and given back. Effect row 0 is the
/// first module's. A knob row is `image::WORDS` (8) codes.
fn knob_rows_free(l: &Lifecycle<Provided<FxRecipe>>, what: &str) {
    let table = (0..8u32)
        .find(|h| {
            l.core
                .as_service(|| l.core.table_info(*h))
                .is_ok_and(|i| i.first == 40)
        })
        .expect("the knob table");
    for code in 48..64 {
        assert_eq!(
            l.core.table_add_at(table, code, 9, code, &[0u8; 96]),
            0,
            "{what}: code {code}"
        );
        assert_eq!(l.core.table_release(table, code), 0);
    }
}

/// A refused load frees the knob rows of the module's first effect, which fx leaves to the loader: the runtime's undo runs the service's `remove` (`package.rs:443`, here
/// `driver.remove`), and the take-down vacates the module's rows (`take_down.rs:177`, here `tables().vacate`), before the module can load again. Also when the refused load replaces a
/// module that was unloaded.
#[test]
fn a_refused_second_effect_leaves_the_first_effects_knob_rows_free_before_a_new_load() {
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let sends = |sel, keys: fn() -> KeysCopy, n: u32, init: fn(&mut Init), salt| Module {
        dsp: Dsp {
            fxs: n,
            salt,
            ..Dsp::default()
        },
        ..module(sel, keys, init, salt)
    };
    let two = sends(3, keys_two, 2, two_send_effects, 3);
    assert_eq!(
        l.load(0, &sends(0, keys_a, 1, one_send_effect, 1)),
        dkrt_sdk::OK
    );
    // one cell is free: the first effect takes it and its knob rows, the second finds none
    assert_eq!(l.load(1, &two), dkrt_sdk::E_PLAN_FIT);
    knob_rows_free(&l, "a refused load");
    // a replace: the module of record 1 goes, a larger one takes its place and is refused
    assert_eq!(
        l.load(1, &sends(1, keys_b, 1, one_send_effect, 5)),
        dkrt_sdk::OK
    );
    l.unload(1);
    assert_eq!(l.load(1, &two), dkrt_sdk::E_PLAN_FIT);
    knob_rows_free(&l, "a refused replace");
    // the cell is free again for the module that fits
    l.unload(0);
    assert_eq!(l.load(1, &two), dkrt_sdk::OK);
    l.unload(1);
}

/// A table that refuses the row of a send cell refuses the load with the table's own status, and gives the cell back: the next load, with the row free, takes it.
#[test]
fn a_refused_send_row_refuses_the_load_and_gives_the_cell_back() {
    let _g = locked();
    let f = fixture(
        ALL.iter()
            .find(|p| p.dyn_types > 0)
            .expect("a device with a DSP")
            .id,
    );
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let one = Module {
        dsp: Dsp {
            fxs: 1,
            salt: 1,
            ..Dsp::default()
        },
        ..module(0, keys_a, one_send_effect, 1)
    };
    // the first send row (code 90, `send_block` of the image) is leased to a consumer that is not the module
    let table = (0..8u32)
        .find(|h| {
            l.core
                .as_service(|| l.core.table_info(*h))
                .is_ok_and(|i| i.first == 90)
        })
        .expect("the send table");
    // a row of the table: the two columns, 96 bytes
    let held = l.core.table_add_at(table, 90, 2, 90, &[0u8; 96]);
    assert_eq!(held, 0, "the test's lease");
    let view = state(&l.core);
    assert_eq!(l.load(0, &one), dkrt_sdk::E_BUSY);
    assert_eq!((state(&l.core), sends_used(&l)), (view, 0));
    assert_eq!(l.core.table_release(table, 90), 0);
    assert_eq!(l.load(0, &one), dkrt_sdk::OK);
    assert_eq!(sends_used(&l), 1);
    l.unload(0);
}

/// A table that refuses a knob's row after the first knob of the effect was written refuses the load, and the first knob's row is not left leased: the rows, pages, cells and
/// owners are as before, and the same module loads once the row is free.
#[test]
fn a_refused_knob_row_refuses_the_load_and_leaves_no_knob_row_leased() {
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    // the knob rows of the image start at code 40: knob 0 is code 40, MIX (word 7) is code 47; the MIX row is leased to a consumer that is not the module
    let table = (0..8u32)
        .find(|h| {
            l.core
                .as_service(|| l.core.table_info(*h))
                .is_ok_and(|i| i.first == 40)
        })
        .expect("the knob table");
    assert_eq!(l.core.table_add_at(table, 47, 2, 47, &[0u8; 96]), 0);
    let view = state(&l.core);
    assert_ne!(l.load(0, &f.a), dkrt_sdk::OK);
    assert_eq!(state(&l.core), view);
    assert_eq!(
        l.core.table_add_at(table, 40, 2, 40, &[0u8; 96]),
        0,
        "knob 0's row is free again"
    );
    assert_eq!(l.core.table_release(table, 40), 0);
    assert_eq!(l.core.table_release(table, 47), 0);
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    l.unload(0);
}
