extern crate std;
use super::*;
use crate::table::{ENTRY_HEAD, HEAD};
use crate::table_fixtures::*;
use crate::*;
use std::vec::Vec;

fn action(name: &str, label: &str, kind: u16) -> ActionItem {
    ActionItem::new(name_hash(name), 0x40, label, kind, 0, 0).unwrap()
}

#[test]
fn actions_and_key_bindings_round_trip_through_the_header() {
    let actions = [
        action("mantra", "Mantra page", action_kind::TRIGGER),
        ActionItem::new(
            name_hash("density"),
            0x68,
            "Density",
            action_kind::VALUE,
            -3,
            32,
        )
        .unwrap(),
    ];
    let bindings = [KeyBindingItem::new(name_hash("mantra"), 0x90, 16, 22)];
    let out = written(&Table {
        actions: &actions,
        key_bindings: &bindings,
        ..Table::default()
    });
    assert_eq!(
        out.len(),
        HEAD + 2 * ENTRY_HEAD + 2 * ACTION_BYTES + KEY_BINDING_BYTES
    );
    let table = ShortcutsTable::of(PackageHeader::parse(&out).unwrap());
    assert_eq!(table.actions().collect::<Vec<_>>(), actions);
    assert_eq!(table.key_bindings().collect::<Vec<_>>(), bindings);
    let density = table.actions().nth(1).unwrap();
    assert_eq!(
        (
            density.label(),
            density.kind(),
            density.min(),
            density.max(),
            density.at()
        ),
        ("Density", action_kind::VALUE, -3, 32, 0x68)
    );
}

#[test]
fn a_module_without_either_table_is_byte_identical_to_one_before_the_tags_existed() {
    let out = written(&Table::default());
    assert_eq!(out.len(), HEAD);
    let table = ShortcutsTable::of(PackageHeader::parse(&out).unwrap());
    assert_eq!(table.actions().count() + table.key_bindings().count(), 0);
}

#[test]
fn a_reader_that_ends_its_tags_at_the_first_unassigned_number_refuses_the_file() {
    // A reader that predates a tag refuses the file with `Tag` (so an older runtime refuses a file with an `IDENTITY` entry: built for a newer runtime); the next unassigned tag is refused the same way.
    let mut out = written(&Table {
        key_bindings: &[KeyBindingItem::new(1, 0x80, 12, 16)],
        ..Table::default()
    });
    assert_eq!(PackageHeader::parse(&out).err(), None);
    out[HEAD..HEAD + 2].copy_from_slice(&(tag::IDENTITY + 1).to_be_bytes());
    assert_eq!(PackageHeader::parse(&out).err(), Some(HeaderError::Tag));
}

#[test]
fn a_label_that_is_not_printable_text_is_refused_at_the_item_and_at_parse() {
    assert!(ActionItem::new(1, 0, "", action_kind::TRIGGER, 0, 0).is_none());
    assert!(ActionItem::new(1, 0, "tab\there", action_kind::TRIGGER, 0, 0).is_none());
    assert!(ActionItem::new(1, 0, &"x".repeat(24), action_kind::TRIGGER, 0, 0).is_none());
    assert!(ActionItem::new(1, 0, "Open", 3, 0, 0).is_none());
    let mut out = written(&Table {
        actions: &[action("a", "Open", action_kind::TRIGGER)],
        ..Table::default()
    });
    out[HEAD + ENTRY_HEAD + 8 + 1] = 0x1f;
    assert_eq!(PackageHeader::parse(&out).err(), Some(HeaderError::Count));
}

#[test]
fn a_key_binding_with_no_hold_key_is_refused_at_parse() {
    let out = written(&Table {
        key_bindings: &[KeyBindingItem::new(1, 0x80, 0, 16)],
        ..Table::default()
    });
    assert_eq!(PackageHeader::parse(&out).err(), Some(HeaderError::Count));
}

#[test]
fn a_label_of_24_bytes_with_no_nul_is_refused_by_the_reader_as_the_writer_refuses_it() {
    let mut out = written(&Table {
        actions: &[action("a", "Open", action_kind::TRIGGER)],
        ..Table::default()
    });
    let label = HEAD + ENTRY_HEAD + 8;
    out[label..label + ACTION_LABEL_BYTES].fill(b'x');
    assert_eq!(PackageHeader::parse(&out).err(), Some(HeaderError::Count));
    // 23 characters and the NUL are the longest label both sides take
    let name = "x".repeat(ACTION_LABEL_BYTES - 1);
    let ok = written(&Table {
        actions: &[action("a", &name, action_kind::TRIGGER)],
        ..Table::default()
    });
    let t = ShortcutsTable::of(PackageHeader::parse(&ok).unwrap());
    assert_eq!(t.actions().next().unwrap().label(), name);
}
