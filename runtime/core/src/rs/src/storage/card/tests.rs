use super::*;

const L: store::Layout = store::Layout { first: 1000, sectors: 4096 };

#[test]
fn blank_sector_is_all_zero_or_all_ff() {
    assert!(is_blank(&[0x00; 512]));
    assert!(is_blank(&[0xff; 512]));
    let mut s = [0u8; 512];
    s[511] = 1;
    assert!(!is_blank(&s));
    let mut s = [0xffu8; 512];
    s[0] = 0;
    assert!(!is_blank(&s));
    assert!(!is_blank(&[0x55; 512]));
}

#[test]
fn scan_reports_the_first_nonblank_sector() {
    let mut buf = [0xffu8; 512 * 4];
    assert_eq!(first_nonblank(&buf), None);
    buf[512 * 2 + 7] = 3;
    buf[512 * 3] = 9;
    assert_eq!(first_nonblank(&buf), Some(2));
}

#[test]
fn probes_are_both_headers_and_both_selection_copies() {
    assert_eq!(probes(&L), [(1000, 0), (1000 + L.header_b(), 0), (L.sel_a(), 1), (L.sel_b(), 1)]);
}

#[test]
fn one_ours_probe_decides_ours_even_with_a_read_error() {
    assert_eq!(probe_state(&[Some(false), Some(true), None, Some(false)]), Some(CARD_OURS));
}

#[test]
fn a_failed_probe_without_ours_is_unreadable() {
    assert_eq!(probe_state(&[Some(false), None, Some(false), Some(false)]), Some(CARD_UNREADABLE));
}

#[test]
fn four_negative_probes_leave_the_decision_to_the_blank_scan() {
    assert_eq!(probe_state(&[Some(false); 4]), None);
}

#[test]
fn writes_outside_the_area_are_refused_for_range_in_every_state() {
    for st in [CARD_UNKNOWN, CARD_OURS, CARD_BLANK, CARD_FOREIGN, CARD_UNREADABLE, CARD_TOO_SMALL] {
        assert_eq!(gate(&L, st, L.first - 1, 512), Gate::Refuse(1));
        assert_eq!(gate(&L, st, L.first + L.sectors, 512), Gate::Refuse(1));
        assert_eq!(gate(&L, st, L.first + L.sectors - 1, 1024), Gate::Refuse(1));
        assert_eq!(gate(&L, st, L.first, 0), Gate::Refuse(1));
        assert_eq!(gate(&L, st, L.first, 100), Gate::Refuse(1));
    }
}

#[test]
fn an_unchecked_card_is_checked_before_a_decision() {
    assert_eq!(gate(&L, CARD_UNKNOWN, L.first + 10, 512), Gate::Check);
}

#[test]
fn foreign_unreadable_and_too_small_cards_refuse_every_write_in_range() {
    for sector in [L.first, L.first + 10, L.sel_a(), L.sel_b()] {
        assert_eq!(gate(&L, CARD_FOREIGN, sector, 512), Gate::Refuse(2));
        assert_eq!(gate(&L, CARD_UNREADABLE, sector, 512), Gate::Refuse(2));
        assert_eq!(gate(&L, CARD_TOO_SMALL, sector, 512), Gate::Refuse(4));
    }
}

#[test]
fn our_card_allows_every_write_in_range() {
    assert_eq!(gate(&L, CARD_OURS, L.first + 10, 512), Gate::Allow);
    assert_eq!(gate(&L, CARD_OURS, L.first, 512 * L.sectors), Gate::Allow);
}

#[test]
fn blank_card_data_write_claims_first() {
    assert_eq!(gate(&L, CARD_BLANK, L.first + 10, 512 * 100), Gate::Claim);
}

#[test]
fn blank_card_write_of_a_marker_sector_marks_ours_without_a_claim() {
    assert_eq!(gate(&L, CARD_BLANK, L.first, 512), Gate::MarkOurs);
    assert_eq!(gate(&L, CARD_BLANK, L.first + L.header_b(), 512), Gate::MarkOurs);
    assert_eq!(gate(&L, CARD_BLANK, L.sel_a(), 512), Gate::MarkOurs);
    assert_eq!(gate(&L, CARD_BLANK, L.sel_b(), 512), Gate::MarkOurs);
    // a range that covers a marker sector in its middle also marks
    assert_eq!(gate(&L, CARD_BLANK, L.first + L.header_b() - 3, 512 * 5), Gate::MarkOurs);
}

#[test]
fn blank_card_write_next_to_a_marker_still_claims() {
    assert_eq!(gate(&L, CARD_BLANK, L.first + 1, 512 * 10), Gate::Claim);
    assert_eq!(gate(&L, CARD_BLANK, L.sel_a() - 1, 512), Gate::Claim);
}
