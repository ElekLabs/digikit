use super::*;
use std::collections::BTreeMap;

/// Firmware memory as a map of words; an address that is not in it cannot be read.
#[derive(Default)]
struct Memory(BTreeMap<u32, u32>);

impl Words for Memory {
    fn word(&self, address: u32) -> Option<u32> {
        self.0.get(&address).copied()
    }
}

const BRAIN: u32 = 0x1000;
const SENTINEL: u32 = BRAIN
    + offset_of!(ViewStackBrain, controller) as u32
    + offset_of!(ViewStackController, sentinel) as u32;
const PREV: u32 = offset_of!(ViewStackNode, prev) as u32;
const NODE_VIEW: u32 = offset_of!(ViewStackNode, view) as u32;

/// A stack whose sentinel's `prev` is the node `top`, which holds the view `view` whose vtable is `class`.
fn stack(top: u32, view: u32, class: u32) -> Memory {
    let mut m = Memory::default();
    m.0.insert(SENTINEL + PREV, top);
    m.0.insert(top + NODE_VIEW, view);
    m.0.insert(view, class);
    m
}

#[test]
fn the_view_before_the_sentinel_is_on_top() {
    let m = stack(0x2000, 0x3000, 0x4000);
    let top = top_view(BRAIN, &m).unwrap().unwrap();
    assert_eq!((top.view(), top.class()), (0x3000, 0x4000));
}

#[test]
fn no_brain_yet_is_no_view() {
    assert_eq!(top_view(0, &Memory::default()), Ok(None));
}

#[test]
fn a_stack_with_only_its_sentinel_is_empty() {
    let m = stack(SENTINEL, 0, 0);
    assert_eq!(top_view(BRAIN, &m), Ok(None));
}

#[test]
fn a_word_that_cannot_be_read_is_asked_again_later() {
    let mut m = stack(0x2000, 0x3000, 0x4000);
    m.0.remove(&(0x2000 + NODE_VIEW));
    assert_eq!(top_view(BRAIN, &m), Err(Unreadable));
    assert_eq!(top_view(BRAIN, &Memory::default()), Err(Unreadable));
}

#[test]
fn a_view_without_a_vtable_is_being_built() {
    let m = stack(0x2000, 0x3000, 0);
    assert_eq!(top_view(BRAIN, &m), Err(Unreadable));
}

#[test]
fn the_ddr_window_reads_aligned_words_inside_it_and_refuses_the_rest() {
    let ddr = DdrWords::new(0x4000_0000, 0x100);
    assert!(ddr.contains(0x4000_0000));
    assert!(ddr.contains(0x4000_00fc), "the last word");
    for outside in [
        0,
        0x3fff_fffc,
        0x4000_0100,
        0x4000_00fe,
        0x4000_0002,
        u32::MAX,
    ] {
        assert!(!ddr.contains(outside), "{outside:#x}");
        assert_eq!(ddr.word(outside), None, "{outside:#x}");
    }
}

const COVER: u32 = 0x100;
const PAGE: u32 = 0x200;
const SUBPAGE: u32 = 0x300;
const OTHER: u32 = 0x400;

/// A stack of views of these classes from the top down. `SUBPAGE` derives from a class that derives from `PAGE`.
fn pages(classes: &[u32]) -> Memory {
    let mut m = Memory::default();
    for (vtable, info) in [(COVER, 0x10), (PAGE, 0x20), (SUBPAGE, 0x30), (OTHER, 0x40)] {
        m.0.insert(vtable - 4, info);
    }
    m.0.insert(0x30 + 8, 0x50);
    m.0.insert(0x50 + 8, 0x20);
    let mut node = SENTINEL;
    for (i, &class) in classes.iter().enumerate() {
        let next = 0x2000 + 0x100 * i as u32;
        let view = 0x8000 + 0x100 * i as u32;
        m.0.insert(node + PREV, next);
        m.0.insert(next + NODE_VIEW, view);
        m.0.insert(view, class);
        node = next;
    }
    m.0.insert(node + PREV, SENTINEL);
    m
}

fn under(classes: &[u32]) -> u32 {
    view_under(BRAIN, &pages(classes), COVER, PAGE)
}

#[test]
fn the_view_is_below_the_cover_whatever_rests_between_them() {
    assert_eq!(under(&[COVER, OTHER, PAGE, OTHER]), 0x8200);
    assert_eq!(under(&[COVER, OTHER, OTHER, PAGE]), 0x8300);
}

#[test]
fn a_class_derives_from_its_base_through_the_typeinfo_chain() {
    assert_eq!(under(&[COVER, SUBPAGE]), 0x8100);
    assert_eq!(view_under(BRAIN, &pages(&[COVER, PAGE]), COVER, SUBPAGE), 0);
}

#[test]
fn anything_over_the_cover_means_none() {
    assert_eq!(under(&[OTHER, COVER, PAGE]), 0);
    assert_eq!(under(&[]), 0);
    assert_eq!(under(&[COVER, OTHER]), 0, "no page at all");
    assert_eq!(view_under(0, &pages(&[COVER, PAGE]), COVER, PAGE), 0);
}

/// Where the text "dkview" is, not on a word, and another text.
const OUR_NAME: u32 = 0x9002;
const STOCK_NAME: u32 = 0x9100;

/// [`pages`] with view `i` (from the top) named `name` and opaque or not.
fn named(classes: &[u32], views: &[(usize, u32, bool)]) -> Memory {
    let mut m = pages(classes);
    m.0.insert(0x9000, u32::from_be_bytes(*b"..dk"));
    m.0.insert(0x9004, u32::from_be_bytes(*b"view"));
    m.0.insert(0x9008, 0);
    m.0.insert(STOCK_NAME, u32::from_be_bytes(*b"Popu"));
    for &(i, name, opaque) in views {
        let view = 0x8000 + 0x100 * i as u32;
        m.0.insert(view + 0x28, name);
        m.0.insert(view + 0x14, u32::from_be_bytes([1, 0, u8::from(opaque), 0]));
    }
    m
}

fn under_named(classes: &[u32], views: &[(usize, u32, bool)]) -> u32 {
    view_under(BRAIN, &named(classes, views), COVER, PAGE)
}

#[test]
fn a_transparent_view_of_a_module_is_known_by_its_name_and_its_opaque_byte() {
    let m = named(&[OTHER], &[(0, OUR_NAME, false)]);
    assert!(is_module_overlay(0x8000, &m));
    assert!(!is_module_overlay(
        0x8000,
        &named(&[OTHER], &[(0, OUR_NAME, true)])
    ));
    assert!(!is_module_overlay(
        0x8000,
        &named(&[OTHER], &[(0, STOCK_NAME, false)])
    ));
    assert!(!is_module_overlay(0x8000, &pages(&[OTHER])), "no name");
    assert!(!is_module_overlay(0, &m));
}

#[test]
fn the_overlays_of_modules_over_the_cover_do_not_hide_the_page() {
    let overlay = (0, OUR_NAME, false);
    assert_eq!(under_named(&[OTHER, COVER, PAGE], &[overlay]), 0x8200);
    let two = [overlay, (1, OUR_NAME, false)];
    assert_eq!(under_named(&[OTHER, OTHER, COVER, PAGE], &two), 0x8300);
}

#[test]
fn a_page_of_a_module_and_a_popup_of_the_firmware_over_the_cover_hide_it() {
    let full = (0, OUR_NAME, true);
    assert_eq!(under_named(&[OTHER, COVER, PAGE], &[full]), 0);
    let popup = [(0, STOCK_NAME, false), (1, OUR_NAME, false)];
    assert_eq!(under_named(&[OTHER, OTHER, COVER, PAGE], &popup), 0);
}

#[test]
fn a_list_that_runs_in_a_circle_ends() {
    let mut m = pages(&[COVER, OTHER, OTHER]);
    // the third node leads back to the second: the sentinel is never reached again
    m.0.insert(0x2200 + PREV, 0x2100);
    assert_eq!(view_under(BRAIN, &m, COVER, PAGE), 0);
}

#[test]
fn the_view_that_the_user_sees_is_the_one_right_below_the_cover() {
    let brain = |classes: &[u32]| view_below_cover(BRAIN, &pages(classes), COVER);
    // the views of `pages` are the same from the top down: the one below the cover is the second
    assert_ne!(brain(&[COVER, OTHER, PAGE]), 0);
    assert_eq!(brain(&[COVER, OTHER, PAGE]), brain(&[COVER, OTHER]));
    assert_eq!(brain(&[OTHER, COVER, PAGE]), 0, "something over the cover");
    assert_eq!(brain(&[COVER]), 0, "nothing below it");
    assert_eq!(view_below_cover(0, &pages(&[COVER, PAGE]), COVER), 0);
}
