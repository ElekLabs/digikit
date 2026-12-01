extern crate std;
use super::*;
#[allow(unused_imports)]
use crate::table::{BOOT_TABLE_MAX, ENTRY_HEAD, HEAD, MAGIC, VERSION};
#[allow(unused_imports)]
use crate::table_fixtures::*;
#[allow(unused_imports)]
use crate::*;
#[allow(unused_imports)]
use std::{vec, vec::Vec};

#[test]
fn a_slot_device_mask_selects_devices_by_runtime_id_and_none_means_all() {
    let first = 1 << SLOT_DEVICES_SHIFT;
    let second = 2 << SLOT_DEVICES_SHIFT;
    assert!(slot_for_device(0, 1) && slot_for_device(SLOT_DSP, 2));
    assert!(slot_for_device(first, 1) && !slot_for_device(first, 2));
    assert!(slot_for_device(first | second | SLOT_DSP, 2) && !slot_for_device(second, 1));
    assert!(!slot_for_device(first, 0) && !slot_for_device(first, 9));
}

#[test]
fn a_hook_device_mask_selects_devices_by_runtime_id_and_none_means_all() {
    let entry = 0x1234;
    assert!(hook_for_device(entry, 1) && hook_for_device(entry, 2));
    assert!(hook_for_device(entry | 1 << HOOK_DEVICES_SHIFT, 1));
    assert!(!hook_for_device(entry | 1 << HOOK_DEVICES_SHIFT, 2));
    assert!(hook_for_device(entry | 3 << HOOK_DEVICES_SHIFT, 2));
    assert!(!hook_for_device(entry | 2 << HOOK_DEVICES_SHIFT, 0));
    assert!(!hook_for_device(entry | 2 << HOOK_DEVICES_SHIFT, 9));
}

#[test]
fn a_hooks_entry_is_a_patch_by_its_offset_bits_whatever_the_device_mask() {
    assert!(hook_is_patch(HOOK_ENTRY_PATCH));
    assert!(hook_is_patch(HOOK_ENTRY_PATCH | 2 << HOOK_DEVICES_SHIFT));
    assert!(
        hook_for_device(HOOK_ENTRY_PATCH | 2 << HOOK_DEVICES_SHIFT, 2)
            && !hook_for_device(HOOK_ENTRY_PATCH | 2 << HOOK_DEVICES_SHIFT, 1)
    );
    assert!(
        !hook_is_patch(0)
            && !hook_is_patch(0x1234)
            && !hook_is_patch((HOOK_ENTRY_PATCH - 1) | (1 << HOOK_DEVICES_SHIFT))
    );
    // a patch item survives the table like a hook item
    let hooks = [
        Pair {
            a: 7,
            b: HOOK_ENTRY_PATCH,
        },
        Pair { a: 9, b: 0x40 },
    ];
    let t = Table {
        hooks: &hooks,
        ..Table::default()
    };
    let mut out = vec![0u8; table_size(&t)];
    write_table(&t, &mut out).unwrap();
    let k = PackageHeader::parse(&out).unwrap();
    assert!(k.hooks().eq(hooks.iter().copied()));
}

/// Bit 23 of a hook entry is the optional flag: it is no part of the offset, the device mask and the patch entry do not read it, and it survives the table.
#[test]
fn the_optional_bit_of_a_hooks_entry_is_apart_from_the_offset_the_mask_and_the_patch_entry() {
    let entry = 0x40 | HOOK_OPTIONAL | 2 << HOOK_DEVICES_SHIFT;
    assert!(hook_is_optional(entry) && !hook_is_optional(0x40 | 2 << HOOK_DEVICES_SHIFT));
    assert_eq!(
        entry & HOOK_ENTRY_MASK,
        0x40,
        "present: the offset without the flag"
    );
    assert!(
        hook_for_device(entry, 2) && !hook_for_device(entry, 1),
        "the mask is read as before"
    );
    assert!(
        !hook_is_patch(entry),
        "absent: an optional hook is no patch"
    );
    assert_eq!(HOOK_ENTRY_MASK & HOOK_OPTIONAL, 0);
    assert_eq!(
        HOOK_OPTIONAL >> HOOK_DEVICES_SHIFT,
        0,
        "the flag is below the device byte"
    );
    let hooks = [Pair { a: 9, b: entry }];
    let t = Table {
        hooks: &hooks,
        ..Table::default()
    };
    let mut out = vec![0u8; table_size(&t)];
    write_table(&t, &mut out).unwrap();
    assert!(PackageHeader::parse(&out)
        .unwrap()
        .hooks()
        .eq(hooks.iter().copied()));
}

#[test]
fn a_slot_item_has_12_bytes_the_entry_included() {
    let t = Table {
        slots: &[Slot {
            id: 1,
            flags: 2,
            entry: 0x300,
        }],
        ..Table::default()
    };
    let out = written(&t);
    assert_eq!(out.len(), HEAD + ENTRY_HEAD + 12);
    assert_eq!(&out[..8], &[b'D', b'K', b'T', b'B', 0, 4, 0, 1]);
    assert_eq!(
        &out[HEAD + ENTRY_HEAD..],
        &[0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 3, 0]
    );
    assert!(PackageHeader::parse(&out)
        .unwrap()
        .slots()
        .eq(t.slots.iter().copied()));
    // an 8-byte slot item, the shape before version 2, is a size error
    assert_eq!(
        PackageHeader::parse(&raw(VERSION, &[(tag::SLOTS, 1, &[0u8; 8])])).unwrap_err(),
        HeaderError::Size
    );
}
