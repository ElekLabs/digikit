use super::{Leave, Selection};
use crate::{Mismatch, Pending};

/// A selection of one module in the state (ticked, saved, loaded).
fn one(ticked: bool, saved: bool, loaded: bool) -> Selection {
    let mut s = Selection::new();
    s.load(1, |_| saved, |_| u8::from(loaded));
    if ticked != saved {
        assert!(s.toggle(0, |_| true));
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
    assert!(!s.toggle(0, |_| false));
    assert_eq!((s.checked(0), s.changes()), (false, 0));
}

#[test]
fn the_fit_question_sees_the_ticks_with_the_new_one() {
    let mut s = Selection::new();
    s.load(2, |i| i == 0, |i| u8::from(i == 0));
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
    s.load(1, |_| false, |_| 2);
    assert_eq!(s.changes(), 0);
    assert!(s.is_loaded(0));
    assert!(!s.checked(5));
    assert!(s.toggle(5, |_| false));
}

#[test]
fn only_a_complete_scan_may_be_saved() {
    let mut s = Selection::new();
    assert!(!s.savable());
    s.load(1, |_| true, |_| 0);
    assert!(s.savable());
    s.unread();
    assert_eq!(
        (s.savable(), s.changes(), s.is_ticked(0)),
        (false, 0, false)
    );
    assert_eq!(s.leave(true), Leave::AskRestart(0));
}
