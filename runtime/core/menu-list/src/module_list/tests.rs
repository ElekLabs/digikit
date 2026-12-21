extern crate std;

use crate::{Category as C, ModuleEntry, ModuleList, Pending, SortKey};
use dkheader::category;
use std::vec::Vec;

fn c(value: u8) -> C {
    C::of(value).unwrap()
}

fn e(name: &'static str, c: C) -> ModuleEntry<'static> {
    ModuleEntry::new(name, name, c)
}

fn card() -> Vec<ModuleEntry<'static>> {
    let mut v = std::vec![
        e("Zeta", c(category::MACHINES)),
        e("alpha", c(category::FX)),
        e("Beta", c(category::MACHINES)),
        e("Gamma", c(category::TOOLS)),
        e("delta", c(category::LFO)),
    ];
    v[2].loaded = true;
    v[3].loaded = true;
    v
}

fn list(entries: &[ModuleEntry<'static>]) -> ModuleList<'static> {
    let mut l = ModuleList::new();
    l.rebuild(entries, 0);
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
    l.set_sort(SortKey::Kind, 0);
    assert_eq!(names(&l), ["Beta", "Zeta", "alpha", "delta", "Gamma"]);
}

#[test]
fn loaded_sort_puts_loaded_first_then_name() {
    let mut l = list(&card());
    l.set_sort(SortKey::Loaded, 0);
    assert_eq!(names(&l), ["Beta", "Gamma", "alpha", "delta", "Zeta"]);
}

#[test]
fn equal_keys_keep_input_order() {
    let l = list(&[
        e("same", c(category::FX)),
        e("SAME", c(category::TOOLS)),
        e("Same", c(category::FX)),
    ]);
    let cats: Vec<_> = (0..3).map(|i| l.visible(i).unwrap().category).collect();
    assert_eq!(cats, [c(category::FX), c(category::TOOLS), c(category::FX)]);
    assert_eq!(l.visible(1).unwrap().name, "SAME");
}

#[test]
fn filter_combinations() {
    let mut l = list(&card());
    l.toggle_category(c(category::MACHINES), 0);
    assert_eq!(names(&l), ["Beta", "Zeta"]);
    l.toggle_category(c(category::FX), 0);
    assert_eq!(names(&l), ["alpha", "Beta", "Zeta"]);
    l.toggle_category(c(category::MACHINES), 0);
    assert_eq!(names(&l), ["alpha"]);
    l.set_filter(c(category::TOOLS), 0);
    assert_eq!(names(&l), ["Gamma"]);
    l.clear_filter(0);
    assert_eq!(l.visible_count(), 5);
    assert!(l.filter().is_empty());
}

#[test]
fn labels_come_from_one_table() {
    let mut l = list(&card());
    assert_eq!(l.filter_label().as_str(), "ALL");
    l.toggle_category(c(category::FX), 0);
    assert_eq!(l.filter_label().as_str(), "FX");
    l.toggle_category(c(category::MACHINES), 0);
    assert_eq!(l.filter_label().as_str(), "MACHINE+FX");
    // Every category at once fits the label buffer, whatever the declaration lists.
    for r in category::ROWS {
        l.toggle_category(c(r.1), 0);
        l.toggle_category(c(r.1), 0);
        l.toggle_category(c(r.1), 0);
    }
    assert_eq!(l.filter().label().as_str(), l.filter_label().as_str());
}

#[test]
fn row_follows_its_module_across_filter_and_sort() {
    let mut l = list(&card());
    let row = l.index_of("Gamma").unwrap();
    assert_eq!(row, 3);
    let row = l.set_sort(SortKey::Kind, row);
    assert_eq!(l.visible(row).unwrap().name, "Gamma");
    let row = l.toggle_category(c(category::TOOLS), row);
    assert_eq!((row, l.visible(row).unwrap().name), (0, "Gamma"));
    let row = l.clear_filter(row);
    assert_eq!(l.visible(row).unwrap().name, "Gamma");
}

#[test]
fn row_clamps_when_its_module_is_filtered_out() {
    let mut l = list(&card());
    let row = l.set_filter(c(category::FX), 4); // Zeta, the last row, is hidden; one row left
    assert_eq!((row, l.visible(row).unwrap().name), (0, "alpha"));
}

#[test]
fn row_follows_its_module_by_id_when_names_repeat() {
    let mut a = ModuleEntry::new("acme/delay", "DELAY", c(category::FX));
    let mut b = ModuleEntry::new("zed/delay", "DELAY", c(category::FX));
    a.loaded = true;
    b.loaded = false;
    let mut l = list(&[a, b]);
    let row = l.index_of("zed/delay").unwrap();
    assert_eq!(l.visible(row).unwrap().id, "zed/delay");
    // Loaded first puts acme/delay on top; zed/delay's row follows by id, not by name.
    let row = l.set_sort(SortKey::Loaded, row);
    assert_eq!(l.visible(row).unwrap().id, "zed/delay");
    let row = l.rebuild(&[b, a], row);
    assert_eq!(l.visible(row).unwrap().id, "zed/delay");
}

#[test]
fn index_of_and_visible_map_rows_and_modules() {
    let l = list(&card());
    assert_eq!(l.index_of("Zeta"), Some(4));
    assert_eq!(l.index_of("nope"), None);
    assert!(l.visible(5).is_none());
}

#[test]
fn pending_counts_split_by_the_filter() {
    let mut v = card();
    v[0].pending = Pending::Load; // Zeta, machine
    v[1].pending = Pending::Unload; // alpha, fx
    v[3].pending = Pending::Unload; // Gamma, tool
    let mut l = list(&v);
    assert_eq!((l.pending_count(), l.hidden_pending_count()), (3, 0));
    l.set_filter(c(category::FX), 0);
    assert_eq!((l.pending_count(), l.hidden_pending_count()), (3, 2));
}

#[test]
fn empty_result_is_a_filter_matching_nothing_on_a_card_with_modules() {
    let mut l = list(&[e("a", c(category::FX))]);
    assert!(!l.is_empty_result());
    l.set_filter(c(category::TOOLS), 0);
    assert!(l.is_empty_result());
    assert!(l.visible(0).is_none());
    assert_eq!(l.set_sort(SortKey::Kind, 3), 0, "no rows: row 0");
    assert!(
        !ModuleList::new().is_empty_result(),
        "an empty card is NO MODULES ON CARD"
    );
}

#[test]
fn rebuild_is_idempotent_and_returns_the_row_of_the_same_module() {
    let mut l = list(&card());
    let before = names(&l);
    assert_eq!(l.rebuild(&card(), 2), 2);
    assert_eq!(names(&l), before);
    // The module moves in a new scan: its row follows it.
    let mut v = card();
    v.insert(0, e("0first", c(category::CORE)));
    let row = l.rebuild(&v, 2);
    assert_eq!(l.visible(row).unwrap().name, "delta");
    // It is gone: clamp.
    let row = l.rebuild(&[e("only", c(category::FX))], row);
    assert_eq!((row, l.visible(row).unwrap().name), (0, "only"));
}

#[test]
fn rebuild_keeps_filter_and_sort_and_caps_entries() {
    let mut l = list(&card());
    l.set_filter(c(category::FX), 0);
    l.set_sort(SortKey::Loaded, 0);
    l.rebuild(&card(), 0);
    assert_eq!((l.sort(), names(&l)), (SortKey::Loaded, std::vec!["alpha"]));
    let many: Vec<_> = (0..200).map(|_| e("x", c(category::FX))).collect();
    l.rebuild(&many, 0);
    assert_eq!(l.visible_count(), crate::MAX_ENTRIES);
}

#[test]
fn entry_index_maps_a_row_back_to_the_given_order() {
    let l = list(&card());
    // name order: alpha(1) Beta(2) delta(4) Gamma(3) Zeta(0)
    let given: Vec<_> = (0..5).map(|r| l.entry_index(r).unwrap()).collect();
    assert_eq!(given, [1, 2, 4, 3, 0]);
    assert_eq!(l.entry_index(5), None);
}

#[test]
fn init_in_place_makes_the_same_list_as_new() {
    let mut slot = core::mem::MaybeUninit::<ModuleList<'static>>::uninit();
    // SAFETY: the slot is valid, aligned and written whole by init.
    let mut l = unsafe {
        ModuleList::init(slot.as_mut_ptr());
        slot.assume_init()
    };
    assert_eq!((l.visible_count(), l.sort()), (0, SortKey::Name));
    l.rebuild(&card(), 0);
    assert_eq!(names(&l), names(&list(&card())));
}

#[test]
fn a_module_with_an_unmet_service_need_is_not_listed() {
    let mut v = card();
    v[0].unmet = true; // Zeta
    v[0].pending = Pending::Load;
    let mut l = list(&v);
    assert_eq!(names(&l), ["alpha", "Beta", "delta", "Gamma"]);
    // not a module the filter hides, and not an empty result when others are listed
    assert_eq!((l.pending_count(), l.hidden_pending_count()), (1, 0));
    l.set_filter(c(category::MACHINES), 0);
    assert_eq!(names(&l), ["Beta"]);
}

#[test]
fn a_card_of_unmet_modules_lists_nothing_and_is_not_a_filter_result() {
    let mut a = e("a", c(category::FX));
    a.unmet = true;
    let l = list(&[a]);
    assert_eq!(l.visible_count(), 0);
    assert!(!l.is_empty_result());
}

#[test]
fn inside_a_kind_modules_are_in_name_order() {
    let mut l = list(&card());
    l.set_sort(SortKey::Kind, 0);
    let machines: Vec<_> = (0..l.visible_count())
        .map(|i| l.visible(i).unwrap())
        .filter(|e| e.category == c(category::MACHINES))
        .map(|e| e.name)
        .collect();
    assert_eq!(machines, ["Beta", "Zeta"]);
}

fn bar(l: &ModuleList<'static>) -> std::string::String {
    let mut out = [0u8; 64];
    let n = l.filter_bar(&mut out);
    std::string::String::from_utf8(out[..n].to_vec()).unwrap()
}

#[test]
fn the_bar_shows_only_while_a_filter_is_on_and_counts_what_it_hides() {
    let mut v = card();
    v[0].pending = Pending::Load; // Zeta, machine
    v[1].pending = Pending::Unload; // alpha, fx
    let mut l = list(&v);
    assert_eq!(bar(&l), "", "no filter, no bar");
    l.set_filter(c(category::FX), 0);
    assert_eq!(bar(&l), "FX +1 HIDDEN");
    l.toggle_category(c(category::MACHINES), 0);
    assert_eq!(bar(&l), "MACHINE+FX", "nothing pending is hidden: no count");
    l.clear_filter(0);
    assert_eq!(bar(&l), "");
}

#[test]
fn the_bar_text_is_cut_to_its_buffer() {
    let mut l = list(&card());
    l.toggle_category(c(category::MACHINES), 0);
    l.toggle_category(c(category::FX), 0);
    let mut out = [0u8; 5];
    assert_eq!(l.filter_bar(&mut out), 5);
    assert_eq!(&out, b"MACHI");
}
