extern crate std;

use super::{SavedList, Scan, Selection};
use crate::selection::Toggle;
use dkrt_sdk::{E_READ, E_SEL_PATH, OK, SEL_PATH};
use std::string::{String, ToString};
use std::vec::Vec;

/// A card: the module files its scan shows and the saved list, which only a commit changes.
pub(crate) struct Card {
    pub(crate) rows: Vec<String>,
    pub(crate) loaded: Vec<u8>,
    /// The files the store holds; none when it could not be counted.
    pub(crate) total: Option<usize>,
    pub(crate) saved: Vec<String>,
    draft: Vec<String>,
    /// Reading the saved path at this index fails.
    bad_path: Option<u32>,
    commits: u32,
}

/// What [`Card::scan`] shows: a copy, so that the card can change after it.
pub(crate) struct Seen {
    rows: Vec<String>,
    loaded: Vec<u8>,
    total: Option<usize>,
}

impl Scan for Seen {
    fn count(&self) -> usize {
        self.rows.len()
    }

    fn total(&self) -> Option<usize> {
        self.total
    }

    fn path(&self, i: usize) -> &[u8] {
        self.rows[i].as_bytes()
    }

    fn loaded(&self, i: usize) -> u8 {
        self.loaded[i]
    }
}

impl Card {
    pub(crate) fn name(i: usize) -> String {
        std::format!("modules/{i}.dkm")
    }

    /// `count` modules, none saved or loaded, all of them shown.
    pub(crate) fn new(count: usize) -> Card {
        Card {
            rows: (0..count).map(Card::name).collect(),
            loaded: std::vec![0; count],
            total: Some(count),
            saved: Vec::new(),
            draft: Vec::new(),
            bad_path: None,
            commits: 0,
        }
    }

    pub(crate) fn scan(&self) -> Seen {
        Seen {
            rows: self.rows.clone(),
            loaded: self.loaded.clone(),
            total: self.total,
        }
    }

    fn save_as(&mut self, saved: &[&str]) {
        self.saved = saved.iter().map(|&p| p.to_string()).collect();
    }
}

impl SavedList for Card {
    fn count(&mut self) -> i32 {
        self.saved.len() as i32
    }

    fn path(&mut self, k: u32, out: &mut [u8; SEL_PATH]) -> i32 {
        if self.bad_path == Some(k) {
            return E_READ;
        }
        let p = self.saved[k as usize].as_bytes();
        out[..p.len()].copy_from_slice(p);
        OK
    }

    fn begin(&mut self) -> i32 {
        self.draft.clear();
        OK
    }

    fn add(&mut self, path: &[u8; SEL_PATH]) -> i32 {
        let n = path.iter().position(|&b| b == 0).unwrap_or(SEL_PATH);
        if n == 0 || n == SEL_PATH {
            return E_SEL_PATH;
        }
        self.draft
            .push(String::from_utf8(path[..n].to_vec()).unwrap());
        OK
    }

    fn commit(&mut self) -> i32 {
        self.saved = core::mem::take(&mut self.draft);
        self.commits += 1;
        OK
    }
}

fn read(card: &mut Card) -> (Selection, Seen) {
    let (mut s, seen) = (Selection::new(), card.scan());
    assert_eq!(s.load(&seen, card), OK);
    (s, seen)
}

/// The user's YES on row `i`, then the save.
fn apply(card: &mut Card, s: &mut Selection, seen: &Seen, rows: &[usize]) {
    for &i in rows {
        assert_eq!(s.toggle(i, |_| true), Toggle::Done);
    }
    assert_eq!(s.save(seen, card), OK);
    s.saved();
}

#[test]
fn a_saved_file_past_what_the_scan_holds_is_kept() {
    let mut card = Card::new(128);
    card.total = Some(130);
    card.save_as(&["modules/129.dkm", "modules/0.dkm"]);
    let (mut s, seen) = read(&mut card);
    apply(&mut card, &mut s, &seen, &[0, 5]);
    assert_eq!(card.saved, ["modules/129.dkm", "modules/5.dkm"]);
}

#[test]
fn a_scan_that_could_not_be_counted_drops_nothing() {
    let mut card = Card::new(2);
    card.total = None;
    card.save_as(&["modules/gone.dkm"]);
    let (mut s, seen) = read(&mut card);
    apply(&mut card, &mut s, &seen, &[1]);
    assert_eq!(card.saved, ["modules/gone.dkm", "modules/1.dkm"]);
}

#[test]
fn a_file_that_a_whole_scan_does_not_show_is_dropped_by_apply() {
    let mut card = Card::new(2);
    card.save_as(&["modules/gone.dkm", "modules/0.dkm"]);
    let (mut s, seen) = read(&mut card);
    assert_eq!(s.changes(), 0);
    apply(&mut card, &mut s, &seen, &[1]);
    assert_eq!(card.saved, ["modules/0.dkm", "modules/1.dkm"]);
}

#[test]
fn a_read_error_half_way_holds_nothing_and_saves_nothing() {
    let mut card = Card::new(3);
    card.save_as(&["modules/0.dkm", "modules/1.dkm", "modules/2.dkm"]);
    card.bad_path = Some(1);
    let (mut s, seen) = (Selection::new(), card.scan());
    assert_eq!(s.load(&seen, &mut card), E_READ);
    assert!(!s.savable());
    assert_eq!(s.save(&seen, &mut card), OK);
    assert_eq!((card.commits, card.saved.len()), (0, 3));
}

#[test]
fn a_read_error_during_the_save_leaves_the_saved_list() {
    let mut card = Card::new(2);
    card.save_as(&["modules/0.dkm", "modules/1.dkm"]);
    let (mut s, seen) = read(&mut card);
    s.toggle(0, |_| true);
    card.bad_path = Some(1);
    assert_eq!(s.save(&seen, &mut card), E_READ);
    assert_eq!((card.commits, card.saved.len()), (0, 2));
}

#[test]
fn a_path_too_long_to_be_saved_cannot_be_ticked_and_the_longest_that_fits_can() {
    let mut card = Card::new(2);
    let name = |n: usize| std::format!("modules/{}.dkm", "x".repeat(n - "modules/.dkm".len()));
    card.rows = std::vec![name(SEL_PATH), name(SEL_PATH - 1)];
    let (mut s, seen) = read(&mut card);
    assert_eq!(s.toggle(0, |_| true), Toggle::PathTooLong);
    assert_eq!(s.changes(), 0);
    apply(&mut card, &mut s, &seen, &[1]);
    assert_eq!(card.saved, [name(SEL_PATH - 1)]);
}

#[test]
fn a_list_that_changed_between_scan_and_apply_gets_the_edits_only() {
    let mut card = Card::new(4);
    card.save_as(&["modules/0.dkm", "modules/1.dkm"]);
    let (mut s, seen) = read(&mut card);
    // another writer reorders the list, adds 3 and takes 1 out
    card.save_as(&["modules/3.dkm", "modules/0.dkm"]);
    apply(&mut card, &mut s, &seen, &[0, 2]);
    assert_eq!(card.saved, ["modules/3.dkm", "modules/2.dkm"]);
}

#[test]
fn the_second_of_two_applies_starts_from_the_first() {
    let mut card = Card::new(3);
    let (mut s, seen) = read(&mut card);
    apply(&mut card, &mut s, &seen, &[2, 0]);
    assert_eq!(card.saved, ["modules/0.dkm", "modules/2.dkm"]);
    apply(&mut card, &mut s, &seen, &[0, 1]);
    assert_eq!(card.saved, ["modules/2.dkm", "modules/1.dkm"]);
}

#[test]
fn safe_mode_saves_the_edits_and_keeps_what_did_not_load() {
    let mut card = Card::new(3);
    card.save_as(&["modules/0.dkm", "modules/1.dkm"]);
    let (mut s, seen) = read(&mut card);
    // nothing is loaded: YES on a saved module takes it out of the selection
    apply(&mut card, &mut s, &seen, &[1]);
    assert_eq!(card.saved, ["modules/0.dkm"]);
}

#[test]
fn a_path_saved_after_the_scan_is_kept_with_the_users_edits() {
    let mut card = Card::new(3);
    card.save_as(&["modules/0.dkm"]);
    let (mut s, seen) = read(&mut card);
    // the workbench uploads a module and selects it while MODULES is open: the scan has no row for it
    card.save_as(&["modules/0.dkm", "modules/new.dkm"]);
    apply(&mut card, &mut s, &seen, &[0, 1]);
    assert_eq!(card.saved, ["modules/new.dkm", "modules/1.dkm"]);
}

#[test]
fn a_path_removed_after_the_scan_stays_removed_unless_the_user_ticked_it() {
    let mut card = Card::new(3);
    card.save_as(&["modules/0.dkm", "modules/1.dkm"]);
    let (mut s, seen) = read(&mut card);
    card.save_as(&[]);
    apply(&mut card, &mut s, &seen, &[2]);
    assert_eq!(card.saved, ["modules/2.dkm"]);
}

#[test]
fn a_gone_file_is_dropped_once_and_the_same_path_saved_again_is_kept() {
    let mut card = Card::new(2);
    card.save_as(&["modules/new.dkm"]);
    let (mut s, seen) = read(&mut card);
    apply(&mut card, &mut s, &seen, &[0]);
    assert_eq!(card.saved, ["modules/0.dkm"]);
    card.save_as(&["modules/0.dkm", "modules/new.dkm"]);
    apply(&mut card, &mut s, &seen, &[1]);
    assert_eq!(
        card.saved,
        ["modules/0.dkm", "modules/new.dkm", "modules/1.dkm"]
    );
}
