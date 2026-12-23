//! The stamp of the values parked for a row of an effect that left.
mod fixture;
use dkrt_abi::profiles::DT2;
use dkrt_test_support::contract::{locked, Lifecycle};
use dkrt_test_support::Provided;
#[allow(unused_imports)]
pub use fixture::file::{builder, DK_SVC_OWNER};
use fixture::*;

/// The parked values are stamped for each row with the module's name, the effect id and the kit (the contract's case 13 covers the module and kit parts): the removal
/// of another module's effect later does not refresh the stamp of a row that was parked before a kit was loaded.
#[test]
fn the_removal_of_another_effect_does_not_refresh_the_stamp_of_a_parked_row() {
    let _g = locked();
    let mut f = fixture(DT2.id);
    f.image = image_with_kit;
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let k = parked_knobs();
    (k.kit)(&l.core, 0);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    let default = (k.get)(&l.core);
    assert_eq!(l.load(1, &f.b), dkrt_sdk::OK);
    (k.set)(&l.core, 0x1234);
    l.unload(0);
    (k.kit_loaded)(&l.core);
    l.unload(1);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    assert_eq!((k.get)(&l.core), default, "a kit was loaded after the row was parked: the removal of another effect does not refresh its stamp");
    l.unload(0);
    (k.kit_reset)();
}
