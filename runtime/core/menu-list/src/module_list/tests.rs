extern crate std;

use crate::{Category as C, ModuleEntry, ModuleList, Pending, SortKey};
use std::vec::Vec;

fn e(name: &'static str, c: C) -> ModuleEntry<'static> {
    ModuleEntry::new(name, c)
}

fn card() -> Vec<ModuleEntry<'static>> {
    let mut v = std::vec![
        e("Zeta", C::Machine),
        e("alpha", C::Fx),
        e("Beta", C::Machine),
        e("Gamma", C::Tool),
        e("delta", C::Lfo),
    ];
    v[2].loaded = true;
    v[3].loaded = true;
    v
}

fn list(entries: &[ModuleEntry<'static>]) -> ModuleList<'static> {
    let mut l = ModuleList::new();
    l.rebuild(entries);
    l
}

fn names(l: &ModuleList<'static>) -> Vec<&'static str> {
    (0..l.visible_count())
        .map(|i| l.visible(i).unwrap().name)
        .collect()
}

#[test]
fn name_sort_ignores_case() {
    assert_eq!(
        names(&list(&card())),
        ["alpha", "Beta", "delta", "Gamma", "Zeta"]
    );
}

#[test]
fn kind_sort_is_category_then_name() {
    let mut l = list(&card());
    l.set_sort(SortKey::Kind);
    assert_eq!(names(&l), ["Beta", "Zeta", "alpha", "delta", "Gamma"]);
}

#[test]
fn loaded_sort_puts_loaded_first_then_name() {
    let mut l = list(&card());
    l.set_sort(SortKey::Loaded);
    assert_eq!(names(&l), ["Beta", "Gamma", "alpha", "delta", "Zeta"]);
}

#[test]
fn equal_keys_keep_input_order() {
    let l = list(&[e("same", C::Fx), e("SAME", C::Tool), e("Same", C::Fx)]);
    let cats: Vec<_> = (0..3).map(|i| l.visible(i).unwrap().category).collect();
    assert_eq!(cats, [C::Fx, C::Tool, C::Fx]);
    assert_eq!(l.visible(1).unwrap().name, "SAME");
}

#[test]
fn filter_combinations() {
    let mut l = list(&card());
    l.toggle_category(C::Machine);
    assert_eq!(names(&l), ["Beta", "Zeta"]);
    l.toggle_category(C::Fx);
    assert_eq!(names(&l), ["alpha", "Beta", "Zeta"]);
    l.toggle_category(C::Machine);
    assert_eq!(names(&l), ["alpha"]);
    l.set_filter(C::Tool);
    assert_eq!(names(&l), ["Gamma"]);
    l.clear_filter();
    assert_eq!(l.visible_count(), 5);
    assert!(l.filter().is_empty());
}

#[test]
fn labels_come_from_one_table() {
    let mut l = list(&card());
    assert_eq!(l.filter_label().as_str(), "ALL");
    l.toggle_category(C::Fx);
    assert_eq!(l.filter_label().as_str(), "FX");
    l.toggle_category(C::Machine);
    assert_eq!(l.filter_label().as_str(), "MACHINE+FX");
    for c in [C::Lfo, C::Tool, C::Core, C::Unknown] {
        l.toggle_category(c);
    }
    assert_eq!(l.filter_label().as_str(), "MACHINE+FX+LFO+TOOL+CORE+OTHER");
    assert_eq!(C::Machine.tag(), "SYN");
}

#[test]
fn cursor_stays_on_its_module_across_filter_and_sort() {
    let mut l = list(&card());
    l.move_cursor(3); // Gamma
    assert_eq!(l.cursor_entry().unwrap().name, "Gamma");
    l.set_sort(SortKey::Kind);
    assert_eq!(l.cursor_entry().unwrap().name, "Gamma");
    l.toggle_category(C::Tool);
    assert_eq!((l.cursor(), l.cursor_entry().unwrap().name), (0, "Gamma"));
    l.clear_filter();
    assert_eq!(l.cursor_entry().unwrap().name, "Gamma");
}

#[test]
fn cursor_clamps_when_its_module_is_filtered_out() {
    let mut l = list(&card());
    l.move_cursor(4); // Zeta, the last row
    l.set_filter(C::Fx); // one row left
    assert_eq!((l.cursor(), l.cursor_entry().unwrap().name), (0, "alpha"));
}

#[test]
fn cursor_moves_by_rows_and_pages_and_stops_at_the_ends() {
    let mut l = list(&card());
    l.move_cursor(-1);
    assert_eq!(l.cursor(), 0);
    l.move_cursor(2);
    assert_eq!(l.cursor(), 2);
    l.page(1, 4);
    assert_eq!(l.cursor(), 4);
    l.page(-1, 3);
    assert_eq!(l.cursor(), 1);
    l.move_cursor(isize::MAX);
    assert_eq!(l.cursor(), 4);
}

#[test]
fn pending_counts_split_by_the_filter() {
    let mut v = card();
    v[0].pending = Pending::Load; // Zeta, machine
    v[1].pending = Pending::Unload; // alpha, fx
    v[3].pending = Pending::Unload; // Gamma, tool
    let mut l = list(&v);
    assert_eq!((l.pending_count(), l.hidden_pending_count()), (3, 0));
    l.set_filter(C::Fx);
    assert_eq!((l.pending_count(), l.hidden_pending_count()), (3, 2));
}

#[test]
fn empty_result_is_a_filter_matching_nothing_on_a_card_with_modules() {
    let mut l = list(&[e("a", C::Fx)]);
    assert!(!l.is_empty_result());
    l.set_filter(C::Tool);
    assert!(l.is_empty_result());
    assert!(l.cursor_entry().is_none());
    l.move_cursor(3);
    assert_eq!(l.cursor(), 0);
    assert!(
        !ModuleList::new().is_empty_result(),
        "an empty card is NO MODULES ON CARD"
    );
}

#[test]
fn rebuild_is_idempotent_and_keeps_the_cursor_by_name() {
    let mut l = list(&card());
    l.move_cursor(2);
    let before = (names(&l), l.cursor());
    l.rebuild(&card());
    assert_eq!((names(&l), l.cursor()), before);
    // The module moves in a new scan: the cursor follows it.
    let mut v = card();
    v.insert(0, e("0first", C::Core));
    l.rebuild(&v);
    assert_eq!(l.cursor_entry().unwrap().name, "delta");
    // It is gone: clamp.
    l.rebuild(&[e("only", C::Fx)]);
    assert_eq!((l.cursor(), l.cursor_entry().unwrap().name), (0, "only"));
}

#[test]
fn rebuild_keeps_filter_and_sort_and_caps_entries() {
    let mut l = list(&card());
    l.set_filter(C::Fx);
    l.set_sort(SortKey::Loaded);
    l.rebuild(&card());
    assert_eq!((l.sort(), names(&l)), (SortKey::Loaded, std::vec!["alpha"]));
    let many: Vec<_> = (0..200).map(|_| e("x", C::Fx)).collect();
    l.rebuild(&many);
    assert_eq!(l.visible_count(), crate::MAX_ENTRIES);
}
