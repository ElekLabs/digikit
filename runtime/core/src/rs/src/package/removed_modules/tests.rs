use super::*;

#[test]
fn a_row_saved_unticked_is_a_removal_and_a_tick_takes_it_back() {
    let _lock = crate::test_lock::lock_shared_with_package();
    unsafe {
        open_for(1);
        edited(b"modules/a.dkm", false);
        assert!(holds(b"modules/a.dkm"));
        edited(b"modules/a.dkm", true);
        assert!(!holds(b"modules/a.dkm"));
        open_for(0);
    }
}
