extern crate std;

use super::{Mark, Marks};
use crate::shortcuts::{ActionId, ActionRow};
use dkrt_sdk::key_pair::KeyPair;
use std::vec::Vec;

fn row() -> ActionRow<'static> {
    ActionRow {
        id: ActionId(1),
        module: "m",
        label: "l",
        keys: KeyPair::none(),
        clashed_by: None,
        clashed_by_more: 0,
        page_only: false,
        changed: false,
    }
}

#[test]
fn a_plain_row_has_no_mark() {
    let marks = Marks::of(&row(), false);
    assert_eq!(marks.first(), None);
    assert_eq!(marks.iter().count(), 0);
}

#[test]
fn each_fact_sets_its_own_mark() {
    let mut r = row();
    r.clashed_by = Some("other");
    assert!(Marks::of(&r, false).has(Mark::Clash));
    assert!(Marks::of(&row(), true).has(Mark::Stock));
    r = row();
    r.changed = true;
    assert!(Marks::of(&r, false).has(Mark::Changed));
    r = row();
    r.page_only = true;
    assert!(Marks::of(&r, false).has(Mark::PageOnly));
}

#[test]
fn a_page_only_row_that_was_changed_shows_page_only_first() {
    let mut r = row();
    r.page_only = true;
    r.changed = true;
    assert_eq!(Marks::of(&r, false).first(), Some(Mark::PageOnly));
    r.page_only = false;
    assert_eq!(Marks::of(&r, false).first(), Some(Mark::Changed));
}

#[test]
fn the_symbols_are_one_character_each() {
    let symbols: Vec<char> = Mark::ORDER.iter().map(|m| m.symbol()).collect();
    assert_eq!(symbols, ['!', '*', 'P', '+']);
}

#[test]
fn the_first_mark_is_the_one_the_user_must_see_first() {
    let mut r = row();
    r.page_only = true;
    r.changed = true;
    let marks = Marks::of(&r, true);
    assert_eq!(marks.first(), Some(Mark::Stock));
    r.clashed_by = Some("other");
    let marks = Marks::of(&r, true);
    assert_eq!(marks.first(), Some(Mark::Clash));
    assert_eq!(
        marks.iter().collect::<Vec<_>>(),
        [Mark::Clash, Mark::Stock, Mark::PageOnly, Mark::Changed]
    );
}
