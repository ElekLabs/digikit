//! The send cell of an effect: the route and amount words a load leaves, and the cell and page row that come back with a reload.
mod fixture;
use dkrt_abi::dsp::{FXW_AMT0, FXW_ROUTE, FX_ROW_WORDS, WIN_FX};
use dkrt_abi::profiles::{ALL, DT2};
use dkrt_svc_fx::fx::Fx;
use dkrt_test_support::contract::{locked, Dsp, Lifecycle, Module};
use dkrt_test_support::{FakeCore, Provided};
#[allow(unused_imports)]
pub use fixture::file::DK_SVC_OWNER;
use fixture::probe::*;
use fixture::*;

/// The effect rows a module's load leaves: the route word of row `k` is 1 for the effects that fit the send cells of the image (`facts`: 2) and the four amount words are 0
/// (the settings hold no amount). This is words 18 to 22 of an effect row (`FXW_ROUTE`, `FXW_AMT0`), as the DSP gets them.
#[test]
fn the_effects_of_a_load_get_route_1_and_zero_amounts() {
    let _g = locked();
    let f = fixture(
        ALL.iter()
            .find(|p| p.dyn_types > 0)
            .expect("a device with a DSP")
            .id,
    );
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let m = Module {
        dsp: Dsp {
            fxs: 2,
            salt: 1,
            ..Dsp::default()
        },
        ..module(3, keys_two, two_send_effects, 1)
    };
    assert_eq!(l.load(0, &m), dkrt_sdk::OK);
    let (route, amt) = l.driver.with_instance(|fx| {
        (
            [fx.dsp().route(0), fx.dsp().route(1)],
            [fx.dsp().amt(0), fx.dsp().amt(1)],
        )
    });
    assert_eq!(route, [1, 1], "the route word of the two effect rows");
    assert_eq!(amt, [[0; 4]; 2], "no send amount");
    assert_eq!(sends_used(&l), 2, "two send cells in use");
    // what the DSP is sent: the route word and the amount words of each row, in the words 18 to 22 of the row
    let wire = l.core.link.borrow().t.words();
    let sent = |at: u32| {
        wire.iter()
            .rev()
            .find(|w| w.0 == WIN_FX && w.1 == at)
            .map(|w| w.2)
    };
    for k in 0..2u32 {
        let row = FX_ROW_WORDS * (6 + k);
        assert_eq!(sent(row + FXW_ROUTE), Some(1), "route word of row {k}");
        for a in 0..4 {
            assert_eq!(sent(row + FXW_AMT0 + a), Some(0), "amount {a} of row {k}");
        }
    }
    l.unload(0);
}

/// The send cells the service holds claims on in the ledger: (module's owner byte, cell).
fn claimed_cells(l: &Lifecycle<Provided<FxRecipe>>) -> std::vec::Vec<(u8, Option<u8>)> {
    let claims = l.core.pool_claims.borrow();
    claims
        .iter()
        .filter(|c| c.0 == dkrt_svc_fx::gen_resources::send_slots::ID)
        .map(|c| (c.1, c.2))
        .collect()
}

/// An effect with a send route that is reloaded gets its send cell back with the module (the unload gives the cell and the page row back, the load takes them again).
/// Docs: docs/plans/extension-model.md, E5b.
#[test]
fn a_reloaded_effect_gets_its_send_cell_and_page_row_back() {
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    // the effect with the default route "send": a send cell
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    assert_eq!(sends_used(&l), 1, "the effect has its send cell");
    assert_eq!(claimed_cells(&l), [(1, Some(0))], "claimed for its module");
    l.core.live_op.set(1);
    assert_eq!(
        l.driver.with_instance(
            |fx| <Fx as dkrt_abi::provider::Provider<FakeCore>>::can_stop(fx, &l.core)
        ),
        Ok(()),
        "an effect with a send route is torn down"
    );
    l.unload(0);
    assert_eq!(sends_used(&l), 0, "the cell is given back with the module");
    assert_eq!(page_owner(&l, 0), 0);
    assert_eq!(claimed_cells(&l), [], "and its claim");
    l.core.live_op.set(0);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    assert_eq!(sends_used(&l), 1, "the route comes back");
    assert_eq!(page_owner(&l, 0), 1);
    assert_eq!(claimed_cells(&l), [(1, Some(0))], "claimed once");
    l.unload(0);
}
