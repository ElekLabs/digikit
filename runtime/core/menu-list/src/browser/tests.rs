extern crate std;

use crate::{Browser, Category, ModuleEntry};
use core::mem::MaybeUninit;
use dkheader::category;
use std::vec::Vec;

fn entry(name: &'static str) -> ModuleEntry<'static> {
    ModuleEntry::new(name, name, Category::of(category::FX).unwrap())
}

fn browser(names: &[&'static str]) -> Browser {
    let mut slot = MaybeUninit::<Browser>::uninit();
    // SAFETY: init writes the whole slot.
    let mut b = unsafe {
        Browser::init(slot.as_mut_ptr());
        slot.assume_init()
    };
    let entries: Vec<_> = names.iter().map(|n| entry(n)).collect();
    b.rebuild(&entries);
    b
}

#[test]
fn step_holds_the_cursor_to_the_rows() {
    let mut b = browser(&["a", "b", "c"]);
    b.step(-1);
    assert_eq!(b.cursor(), 0);
    b.step(2);
    assert_eq!(b.cursor(), 2);
    b.step(5);
    assert_eq!(b.cursor(), 2);
    b.step(-1);
    assert_eq!(b.cursor(), 1);
}

#[test]
fn an_empty_browser_keeps_the_cursor_at_zero() {
    let mut b = browser(&[]);
    b.step(3);
    assert_eq!((b.cursor(), b.count(), b.entry_index(0)), (0, 0, None));
}

#[test]
fn the_cursor_follows_its_module_when_the_entries_change() {
    let mut b = browser(&["b", "c", "d"]);
    b.step(1); // on c
    b.rebuild(&[entry("a"), entry("b"), entry("c"), entry("d")]);
    assert_eq!(b.cursor(), 2);
    assert_eq!(b.entry_index(b.cursor()), Some(2));
}

#[test]
fn the_cursor_is_clamped_when_its_module_leaves() {
    let mut b = browser(&["a", "b", "c"]);
    b.step(2);
    b.rebuild(&[entry("a")]);
    assert_eq!(b.cursor(), 0);
}
