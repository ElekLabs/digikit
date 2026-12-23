use super::*;
use dkrt_sdk::keys;

const DOWN: u32 = 1;

fn page(count: usize, fit: usize) -> TextPage {
    let mut p = TextPage::new();
    p.set_rows(count, fit);
    p
}

#[test]
fn the_first_down_moves_the_page_and_it_rests_at_both_ends() {
    let mut p = page(9, 5);
    assert_eq!(
        p.key(0, keys::UP, DOWN),
        TextStep::Consumed,
        "up at the top takes the key and nothing moves"
    );
    assert_eq!(p.key(0, keys::DOWN, DOWN), TextStep::Moved);
    assert_eq!(p.top(), 1, "no dead zone: the first press scrolls");
    for _ in 0..10 {
        p.key(0, keys::DOWN, DOWN);
    }
    assert_eq!(p.top(), 4, "the last row rests at the bottom");
    assert_eq!(p.key(0, keys::DOWN, DOWN), TextStep::Consumed);
    for _ in 0..10 {
        p.key(0, keys::UP, DOWN);
    }
    assert_eq!(p.top(), 0);
}

#[test]
fn no_and_the_other_keys_are_the_firmwares() {
    let mut p = page(9, 5);
    assert_eq!(p.key(0, keys::NO, DOWN), TextStep::Unhandled);
    assert_eq!(
        p.key(0, keys::NO, 1 << 4),
        TextStep::Unhandled,
        "the release that closes the page"
    );
    assert_eq!(p.key(0, keys::YES, DOWN), TextStep::Unhandled);
    assert_eq!(p.top(), 0);
}

#[test]
fn the_level_knob_moves_the_page_and_stops_at_the_ends() {
    let mut p = page(30, 5);
    // the list's feel: the first counts from rest are swallowed, then a row per detent
    assert_eq!(p.turn(0, 6, false), TextStep::Consumed);
    assert_eq!(p.turn(0, 6, false), TextStep::Consumed);
    assert_eq!(p.top(), 0);
    assert_eq!(p.turn(0, 6, false), TextStep::Moved);
    assert_eq!(p.top(), 1);
    for t in 1..200 {
        p.turn(t * 100, 5, true);
    }
    assert_eq!(p.top(), 25, "the last row rests at the bottom");
}

#[test]
fn a_refill_keeps_the_top_and_a_shrunk_page_is_clamped() {
    let mut p = page(30, 5);
    for _ in 0..12 {
        p.key(0, keys::DOWN, DOWN);
    }
    p.set_rows(30, 5);
    assert_eq!(
        p.top(),
        12,
        "a draw with the same rows does not move the page"
    );
    p.set_rows(10, 5);
    assert_eq!(p.top(), 5, "fewer rows: the last row at the bottom");
    p.to_top();
    p.set_rows(30, 5);
    assert_eq!(p.top(), 0);
}

#[test]
fn a_page_that_fits_never_scrolls() {
    let mut p = page(4, 5);
    assert_eq!(p.key(0, keys::DOWN, DOWN), TextStep::Consumed);
    assert_eq!(p.top(), 0);
}
