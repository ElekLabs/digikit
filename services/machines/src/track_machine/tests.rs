use super::*;
use dkrt_abi::profiles::{DN2, DT2, ST};
use dkrt_test_support::FakeCore;

/// The codes of a module's page: the knob has code 41 on every page of the module's type, no page for a stock type.
fn page_code(ty: i32) -> Option<i32> {
    (ty >= 16).then_some(41)
}

#[test]
fn one_of_our_types_is_barred_from_the_first_track_past_the_devices_count() {
    for (p, tracks) in [(DT2, 16), (DN2, 16), (ST, 8)] {
        let core = FakeCore::on_device(p.id);
        let ours = p.dyn_type_first as i32;
        let last = TrackMachine::of(&core, tracks - 1, ours);
        assert_eq!(last, TrackMachine::Usable(ours), "{}", p.id);
        assert_eq!(last.knob_code(page_code), 41);
        assert_eq!(last.multi_code(0, page_code), 41);
        assert_eq!(last.multi_code(1, page_code), 41);
        let past = TrackMachine::of(&core, tracks, ours);
        assert_eq!(past, TrackMachine::Barred, "{}", p.id);
        assert_eq!(past.ty(), -1, "no page of ours");
        assert_eq!(past.knob_code(page_code), SourcePages::SKIP);
        assert_eq!(past.multi_code(0, page_code), SourcePages::SKIP);
        assert_eq!(past.multi_code(1, page_code), SourcePages::SKIP);
    }
}

#[test]
fn a_stock_type_past_the_count_keeps_the_stock_lookup_and_is_skipped_on_a_later_page() {
    let core = FakeCore::on_device(ST.id);
    let stock = TrackMachine::of(&core, ST.tracks - 1, 1);
    assert_eq!(stock, TrackMachine::Usable(1));
    assert_eq!(stock.knob_code(page_code), TrackMachine::STOCK);
    assert_eq!(stock.multi_code(0, page_code), TrackMachine::STOCK);
    assert_eq!(stock.multi_code(1, page_code), SourcePages::SKIP);
}
