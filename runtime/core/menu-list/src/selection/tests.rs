extern crate std;

use super::saved_list::tests::Card;
use super::{Leave, Selection, Toggle};
use crate::{Mismatch, Pending};
use dkrt_sdk::OK;

/// A scan of rows `a`, `b`, ... with these loaded states, over a saved list that holds the paths of the `saved` rows.
pub(crate) fn loaded(
    count: usize,
    saved: impl Fn(usize) -> bool,
    loaded: impl Fn(usize) -> u8,
) -> Selection {
    let mut card = Card::new(count);
    card.loaded = (0..count).map(&loaded).collect();
    card.saved = (0..count).filter(|&i| saved(i)).map(Card::name).collect();
    let mut s = Selection::new();
    assert_eq!(s.read(&mut card), OK);
    s.load(&card.scan());
    s
}

/// A selection of one module in the state (ticked, saved, loaded).
fn one(ticked: bool, saved: bool, is_loaded: bool) -> Selection {
    let mut s = loaded(1, |_| saved, |_| u8::from(is_loaded));
    if ticked != saved {
        assert_eq!(s.toggle(0, |_| true), Toggle::Done);
    }
    s
}

#[test]
fn every_mix_of_ticked_saved_and_loaded_has_its_mark_pending_and_mismatch() {
    use Mismatch::{None as Same, NotLoaded, UnloadsAtRestart};
    use Pending::{Load, None, Unload};
    // ticked, saved, loaded -> check mark, pending, mismatch
    let rows = [
        (false, false, false, false, None, Same),
        (true, false, false, true, Load, Same),
        (false, true, false, false, None, Same),
        (true, true, false, false, None, NotLoaded),
        (false, false, true, false, None, UnloadsAtRestart),
        (true, false, true, true, None, Same),
        (false, true, true, false, Unload, Same),
        (true, true, true, true, None, Same),
    ];
    for (ticked, saved, loaded, check, pending, mismatch) in rows {
        let s = one(ticked, saved, loaded);
        let got = (s.checked(0), s.pending(0), s.mismatch(0));
        assert_eq!(got, (check, pending, mismatch), "{ticked} {saved} {loaded}");
    }
}

#[test]
fn a_module_that_does_not_fit_stays_unticked() {
    let mut s = one(false, false, false);
    assert_eq!(s.toggle(0, |_| false), Toggle::DoesNotFit);
    assert_eq!((s.checked(0), s.changes()), (false, 0));
}

#[test]
fn the_fit_question_sees_the_ticks_with_the_new_one() {
    let mut s = loaded(2, |i| i == 0, |i| u8::from(i == 0));
    let mut seen = [0u8; 2];
    s.toggle(1, |p| {
        // SAFETY: the pointer is the ticks array of at least two bytes
        seen = unsafe { [*p, *p.add(1)] };
        true
    });
    assert_eq!(seen, [1, 1]);
}

#[test]
fn leave_asks_only_with_changes_and_safe_mode_always_asks() {
    let mut s = one(false, false, false);
    assert_eq!(s.leave(false), Leave::Close);
    assert_eq!(s.leave(true), Leave::AskRestart(0));
    s.toggle(0, |_| true);
    assert_eq!(s.leave(false), Leave::Ask(1));
    assert_eq!(s.leave(true), Leave::AskRestart(1));
}

#[test]
fn discard_drops_the_ticks_and_saved_keeps_them() {
    let mut s = one(true, false, false);
    s.discard();
    assert_eq!((s.changes(), s.checked(0)), (0, false));
    s.toggle(0, |_| true);
    s.saved();
    assert_eq!(s.changes(), 0);
    assert_eq!(s.mismatch(0), Mismatch::NotLoaded);
}

#[test]
fn a_rescan_replaces_the_ticks_and_a_row_past_the_end_is_nothing() {
    let mut s = one(true, false, false);
    assert_eq!(s.changes(), 1);
    s = loaded(1, |_| false, |_| 2);
    assert_eq!(s.changes(), 0);
    assert!(s.is_loaded(0));
    assert!(!s.checked(5));
    assert_eq!(s.toggle(5, |_| false), Toggle::Done);
}

/// The selection over `card` as a scan of it shows it.
fn scanned(card: &mut Card) -> Selection {
    let mut s = Selection::new();
    assert_eq!(s.read(card), OK);
    s.load(&card.scan());
    s
}

#[test]
fn a_saved_path_without_a_row_makes_fit_unknown_only_on_a_cut_list() {
    let mut card = Card::new(2);
    card.saved = std::vec![Card::name(0), Card::name(7)];
    // a complete list: the file of that path was deleted, and it takes nothing
    assert!(!scanned(&mut card).fit_unknown(1));
    card.cut = true;
    assert!(scanned(&mut card).fit_unknown(1));
    // a cut list that shows every saved module is judged in full
    card.saved.pop();
    assert!(!scanned(&mut card).fit_unknown(1));
}

#[test]
fn unread_needs_make_fit_unknown_for_a_ticked_row_or_the_one_asked_about() {
    let mut card = Card::new(3);
    card.unread = std::vec![2];
    let mut s = scanned(&mut card);
    assert!(!s.fit_unknown(0));
    assert!(s.fit_unknown(2));
    assert_eq!(s.toggle(2, |_| true), Toggle::Done);
    assert!(s.fit_unknown(0));
    s.discard();
    assert!(!s.fit_unknown(0));
}

#[test]
fn only_what_was_read_may_be_saved() {
    let mut s = Selection::new();
    assert!(!s.savable());
    s = loaded(1, |_| true, |_| 0);
    assert!(s.savable());
    s.unread();
    assert_eq!(
        (s.savable(), s.changes(), s.is_ticked(0)),
        (false, 0, false)
    );
    assert_eq!(s.leave(true), Leave::AskRestart(0));
}

/// What the menu tells the runtime as the user's removals and additions; a saved module that is not loaded (safe mode) counts as any other.
#[test]
fn the_edits_are_the_rows_whose_tick_differs_from_the_saved_one() {
    let mut s = loaded(3, |i| i < 2, |_| 0);
    assert_eq!(s.edits().count(), 0);
    s.toggle(1, |_| true);
    s.toggle(2, |_| true);
    assert_eq!(
        s.edits().collect::<std::vec::Vec<_>>(),
        [(1, false), (2, true)]
    );
}
