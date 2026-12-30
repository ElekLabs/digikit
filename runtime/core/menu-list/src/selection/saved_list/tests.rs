extern crate std;

use super::{SavedList, Scan, Selection};
use crate::selection::Toggle;
use dkrt_sdk::{E_BUSY, E_NOT_FOUND, E_READ, E_SEL_PATH, OK, SEL_PATH};
use std::string::{String, ToString};
use std::vec::Vec;

/// A card: the module files its scan shows and the saved list, which only a commit changes.
pub(crate) struct Card {
    pub(crate) rows: Vec<String>,
    pub(crate) loaded: Vec<u8>,
    pub(crate) saved: Vec<String>,
    /// Files the store holds beside `rows`: the scan does not show them.
    unshown: Vec<String>,
    draft: Vec<String>,
    /// The scan does not say it shows all of the card.
    pub(crate) cut: bool,
    /// The rows whose needs the scan could not read.
    pub(crate) unread: Vec<usize>,
    /// Reading the saved path at this index fails.
    bad_path: Option<u32>,
    commits: u32,
    /// The error the store answers when it is asked for a file.
    lost: Option<i32>,
    /// How often it was asked.
    asked: u32,
}

/// What [`Card::scan`] shows: a copy, so that the card can change after it.
pub(crate) struct Seen {
    rows: Vec<String>,
    loaded: Vec<u8>,
    cut: bool,
    unread: Vec<usize>,
}

impl Scan for Seen {
    fn count(&self) -> usize {
        self.rows.len()
    }

    fn path(&self, i: usize) -> &[u8] {
        self.rows[i].as_bytes()
    }

    fn loaded(&self, i: usize) -> u8 {
        self.loaded[i]
    }

    fn needs_unread(&self, i: usize) -> bool {
        self.unread.contains(&i)
    }

    fn cut(&self) -> bool {
        self.cut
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
            saved: Vec::new(),
            unshown: Vec::new(),
            draft: Vec::new(),
            cut: false,
            unread: Vec::new(),
            bad_path: None,
            commits: 0,
            lost: None,
            asked: 0,
        }
    }

    pub(crate) fn scan(&self) -> Seen {
        Seen {
            rows: self.rows.clone(),
            loaded: self.loaded.clone(),
            cut: self.cut,
            unread: self.unread.clone(),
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

    fn file(&mut self, path: &[u8; SEL_PATH]) -> i32 {
        let n = path.iter().position(|&b| b == 0).unwrap_or(SEL_PATH);
        let held = |p: &String| p.as_bytes() == &path[..n];
        self.asked += 1;
        match self.lost {
            Some(e) => e,
            None if self.rows.iter().chain(&self.unshown).any(held) => OK,
            None => E_NOT_FOUND,
        }
    }
}

fn read(card: &mut Card) -> (Selection, Seen) {
    let mut s = Selection::new();
    assert_eq!(s.read(card), OK);
    let seen = card.scan();
    s.load(&seen);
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
    card.unshown = std::vec![Card::name(129)];
    card.save_as(&["modules/129.dkm", "modules/0.dkm"]);
    let (mut s, seen) = read(&mut card);
    apply(&mut card, &mut s, &seen, &[0, 5]);
    assert_eq!(card.saved, ["modules/129.dkm", "modules/5.dkm"]);
}

#[test]
fn a_store_that_cannot_say_whether_the_file_is_there_keeps_the_path() {
    let mut card = Card::new(2);
    card.save_as(&["modules/gone.dkm"]);
    let (mut s, seen) = read(&mut card);
    card.lost = Some(E_READ);
    apply(&mut card, &mut s, &seen, &[1]);
    assert_eq!(card.saved, ["modules/gone.dkm", "modules/1.dkm"]);
}

#[test]
fn a_store_that_could_not_say_once_is_not_asked_again() {
    let mut card = Card::new(2);
    let gone = ["modules/a.dkm", "modules/b.dkm", "modules/c.dkm"];
    card.save_as(&gone);
    let (mut s, seen) = read(&mut card);
    card.lost = Some(E_BUSY);
    apply(&mut card, &mut s, &seen, &[1]);
    assert_eq!(card.asked, 1);
    assert_eq!(card.saved, [gone[0], gone[1], gone[2], "modules/1.dkm"]);
}

#[test]
fn a_path_with_no_file_is_dropped_by_apply() {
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
    assert_eq!(s.read(&mut card), E_READ);
    s.load(&seen);
    assert!(!s.savable());
    assert_eq!(s.save(&seen, &mut card), OK);
    assert_eq!((card.commits, card.saved.len()), (0, 3));
}

#[test]
fn a_read_error_during_the_save_leaves_the_saved_list() {
    let mut card = Card::new(2);
    card.save_as(&["modules/0.dkm", "modules/1.dkm"]);
    let (mut s, seen) = read(&mut card);
    s.toggle(1, |_| true);
    card.bad_path = Some(1);
    assert_eq!(s.save(&seen, &mut card), E_READ);
    assert_eq!((card.commits, card.saved.len()), (0, 2));
    assert!(card.draft.is_empty(), "the draft is given back");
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
    card.unshown.push("modules/new.dkm".to_string());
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
fn a_file_that_is_there_again_at_the_save_is_kept() {
    let mut card = Card::new(2);
    card.save_as(&["modules/new.dkm"]);
    let (mut s, seen) = read(&mut card);
    // installed while MODULES is open: the scan has no row for it
    card.unshown.push("modules/new.dkm".to_string());
    apply(&mut card, &mut s, &seen, &[0]);
    assert_eq!(card.saved, ["modules/new.dkm", "modules/0.dkm"]);
}

#[test]
fn a_module_uploaded_and_selected_between_the_read_and_the_scan_is_kept() {
    let mut card = Card::new(1);
    let mut s = Selection::new();
    assert_eq!(s.read(&mut card), OK);
    card.rows.push("modules/new.dkm".to_string());
    card.loaded.push(0);
    card.save_as(&["modules/new.dkm"]);
    let seen = card.scan();
    s.load(&seen);
    apply(&mut card, &mut s, &seen, &[0]);
    assert_eq!(card.saved, ["modules/new.dkm", "modules/0.dkm"]);
}
