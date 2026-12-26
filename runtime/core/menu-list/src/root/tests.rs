extern crate std;

use super::*;
use crate::menu_rows::fake::FakeMenuRows;
use crate::NoMenuRows;
use std::format;
use std::string::{String, ToString};
use std::vec::Vec;

const E_BUSY: i32 = -12;

fn texts(root: &RootList, rows: &impl MenuRows) -> Vec<String> {
    (0..root.count())
        .map(|i| {
            let mut t = RowText::EMPTY;
            root.text(rows, i, &mut t);
            t.as_str().to_string()
        })
        .collect()
}

fn text(root: &RootList, rows: &impl MenuRows, row: usize) -> String {
    texts(root, rows)[row].clone()
}

#[test]
fn with_no_module_row_there_are_the_fixed_rows_and_no_line() {
    let root = RootList::new("", &NoMenuRows);
    assert_eq!(
        texts(&root, &NoMenuRows),
        ["ABOUT", "HEALTH", "MEMORY", "MODULES", "SHORTCUTS"]
    );
    assert_eq!(root.first_module(), None);
    assert_eq!(root.action(0), RootAction::About);
    assert_eq!(root.action(3), RootAction::Modules);
    assert_eq!(root.action(4), RootAction::Shortcuts);
}

#[test]
fn module_rows_follow_the_fixed_ones_by_name_without_case() {
    let mut rows = FakeMenuRows::new();
    for name in ["TRACKS", "fx routing", "Projects"] {
        rows.add(name);
    }
    let root = RootList::new("", &rows);
    assert_eq!(
        texts(&root, &rows)[5..],
        ["fx routing", "Projects", "TRACKS"]
    );
    assert_eq!(root.first_module(), Some(5));
    assert_eq!(root.action(5), RootAction::Module);
}

#[test]
fn safe_mode_puts_its_row_on_top_and_moves_the_line() {
    let mut rows = FakeMenuRows::new();
    rows.add("TRACKS");
    let root = RootList::new("KEY HELD", &rows);
    assert_eq!(text(&root, &rows, 0), "SAFE: KEY HELD");
    assert_eq!(text(&root, &rows, 1), "ABOUT");
    assert_eq!(root.action(0), RootAction::Safe);
    assert_eq!(root.action(1), RootAction::About);
    assert_eq!(root.first_module(), Some(6));
}

#[test]
fn nothing_is_read_again_until_the_revision_moves() {
    let mut rows = FakeMenuRows::new();
    rows.add("B");
    let mut root = RootList::new("", &rows);
    assert_eq!(root.sync(&rows, 5), None);
    rows.add("A");
    assert_eq!(root.sync(&rows, 5), Some(6), "B moved down under A");
    assert_eq!(root.sync(&rows, 6), None);
}

#[test]
fn the_cursor_stays_on_its_row_while_others_come_and_go() {
    let mut rows = FakeMenuRows::new();
    let a = rows.add("A");
    rows.add("C");
    let mut root = RootList::new("", &rows);
    rows.add("B");
    assert_eq!(root.sync(&rows, 6), Some(7));
    rows.remove(a);
    assert_eq!(root.sync(&rows, 7), Some(6));
    assert_eq!(text(&root, &rows, 6), "C");
    // a fixed row does not move
    rows.add("0");
    assert_eq!(root.sync(&rows, 2), Some(2));
}

#[test]
fn when_its_row_goes_the_cursor_takes_the_nearest_row() {
    let mut rows = FakeMenuRows::new();
    rows.add("A");
    let b = rows.add("B");
    let c = rows.add("C");
    let mut root = RootList::new("", &rows);
    rows.remove(b);
    assert_eq!(root.sync(&rows, 6), Some(6), "the row that took its place");
    rows.remove(c);
    assert_eq!(root.sync(&rows, 6), Some(5), "the last row went");
}

#[test]
fn a_module_loaded_again_keeps_the_cursor() {
    let mut rows = FakeMenuRows::new();
    rows.add("SAME");
    let second = rows.add("SAME");
    let mut root = RootList::new("", &rows);
    rows.reload(second);
    assert_eq!(root.sync(&rows, 6), Some(6));
    assert_eq!(root.open(&rows, 6), None);
    assert_eq!((rows.opens(), rows.opened()), (1, second));
}

#[test]
fn a_row_that_is_gone_opens_nothing_and_the_rows_are_read_again() {
    let mut rows = FakeMenuRows::new();
    let a = rows.add("A");
    let mut root = RootList::new("", &rows);
    rows.remove(a);
    assert_eq!(root.open(&rows, 5), None);
    assert_eq!(rows.opens(), 0);
    assert_eq!(root.sync(&rows, 5), Some(4));
    assert_eq!(root.count(), 5);
}

#[test]
fn a_refusal_is_told() {
    let mut rows = FakeMenuRows::new();
    rows.add("A");
    rows.refuse(E_BUSY);
    let mut root = RootList::new("", &rows);
    assert_eq!(root.open(&rows, 5), Some(E_BUSY));
    assert_eq!(root.open(&rows, 0), None, "a fixed row is not opened here");
}

#[test]
fn the_root_takes_one_row_for_each_module_record_and_no_more() {
    let mut rows = FakeMenuRows::new();
    for i in 0..=MODULE_ROWS {
        rows.add(&format!("M{:02}", MODULE_ROWS - i));
    }
    let root = RootList::new("", &rows);
    assert_eq!(root.count(), 5 + MODULE_ROWS);
    assert_eq!(text(&root, &rows, 5), "M01");
    assert_eq!(text(&root, &rows, root.count() - 1), "M64");
}
