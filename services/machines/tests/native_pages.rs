//! The native pages of a loaded module (`native_page/`) are in the table of the owner.
mod fixture;

use dkrt_test_support::contract::Lifecycle;
use dkrt_test_support::Provided;
pub use fixture::file::*;
use fixture::*;

/// The pages of a module with canvas pages are in the owner's table while it is loaded: a device whose machine has page rows gets the pair that replaces its pages, the other the one
/// page appended (type of the machine, page 1). An unload takes them out again, so the firmware's lookups see stock pages.
#[test]
fn the_native_pages_of_a_module_are_in_the_table_while_it_is_loaded() {
    use dkrt_test_support::contract::locked;
    let _g = locked();
    for p in dkrt_abi::profiles::ALL.iter().filter(|p| p.has_dsp) {
        let f = fixture(p.id);
        let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
        let ty = DYN_TYPE_FIRST + 7;
        let m = module(3, keys_pinned_last, native_page, 1);
        assert_eq!(l.load(3, &m), dkrt_sdk::OK);
        let seen = || {
            l.driver.with_instance(|o| {
                let t = o.pages();
                (
                    t.armed(),
                    t.page(ty, 0).map(|p| p.flags()),
                    t.page(ty, 1).map(|p| p.flags()),
                    t.page_count(ty, 5),
                )
            })
        };
        match seen() {
            (true, Some(first), Some(second), count) => {
                assert_eq!((first, second, count), (1, 2, 2), "a replacement pair")
            }
            other => assert_eq!(other, (true, None, Some(0), 6), "one page appended"),
        }
        l.unload(3);
        assert_eq!(seen(), (false, None, None, 5), "an unload takes them out");
    }
}
