//! Which words of a sound the table of the smoother's hook holds (`ChoiceWords`): after a module loads, changes, leaves, and while its type is a MISSING placeholder.
mod fixture;

use dkrt_abi::profiles::{DN2, DT2};
use dkrt_svc_machines::choices::ChoiceWords;
use dkrt_test_support::contract::{locked, Init, Lifecycle, Module};
use dkrt_test_support::{Driver, Provided};
pub use fixture::file::*;
use fixture::modules::{declares, module, Entries};
use fixture::*;

/// A number on the first knob and an on/off choice on the second.
fn number_and_choice(i: &mut Init) {
    let mut d = Entries::new();
    let m = d.machine("Choice", "CHC");
    d.knob_page(m, "Choice", "CHC");
    d.knob(m, "Level", "LEVEL", 100);
    let mode = d.knob(m, "Mode", "MODE", 0);
    d.parameter(mode).feel = dkrt_sdk::rows::ROW_ONOFF as _;
    d.parameter(mode).max = 1 << 8;
    declares(i, &d);
}

/// The same machine with both knobs numbers.
fn numbers(i: &mut Init) {
    let mut d = Entries::new();
    let m = d.machine("Choice", "CHC");
    d.knob_page(m, "Choice", "CHC");
    d.knob(m, "Level", "LEVEL", 100);
    d.knob(m, "Mode", "MODE", 0);
    declares(i, &d);
}

/// How many words of each machine row are choices.
fn held() -> Vec<(usize, u32)> {
    let words = ChoiceWords::bound();
    (0..dkrt_sdk::limits::MACHINE_ROWS)
        .map(|k| {
            let [a, b] = words.of_type(k);
            (k, a.count_ones() + b.count_ones())
        })
        .filter(|&(_, n)| n != 0)
        .collect()
}

#[test]
fn the_table_holds_the_choices_of_the_loaded_machines_only() {
    let _g = locked();
    for dev in [DT2.id, DN2.id] {
        let f = fixture(dev);
        let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
        let choice: Module = module(0, keys_a, number_and_choice, 1);
        let number: Module = module(0, keys_a, numbers, 2);
        assert_eq!(held(), [], "dev {dev}: nothing loaded");
        assert_eq!(l.load(0, &choice), dkrt_sdk::OK);
        let row = rows_owned_by(&l.core, 1)[0];
        assert_eq!(held(), [(row, 1)], "dev {dev}: the on/off knob alone");
        l.unload(0);
        assert_eq!(held(), [], "dev {dev}: unloaded");
        assert_eq!(l.load(0, &number), dkrt_sdk::OK);
        assert_eq!(held(), [], "dev {dev}: changed to two numbers");
        l.unload(0);
        assert_eq!(l.load(0, &choice), dkrt_sdk::OK);
        // a reload that does not bring the module back leaves the MISSING placeholder: it has no choices
        l.core.live_op.set(1);
        l.unload(0);
        assert_eq!(held(), [], "dev {dev}: MISSING placeholder");
        unsafe { l.driver.live_done(&l.core) };
        assert_eq!(held(), []);
    }
}
