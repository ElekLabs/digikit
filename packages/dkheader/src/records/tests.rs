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

fn payload_table(payloads: &[Payload]) -> Vec<u8> {
    let t = Table {
        payloads,
        ..Table::default()
    };
    let mut out = vec![0u8; table_size(&t)];
    write_table(&t, &mut out).unwrap();
    out
}

#[test]
fn payload_items_round_trip() {
    let items = [
        Payload {
            service: name_hash("machines"),
            kind: 3,
            offset: 0x400,
            bytes: 96,
        },
        Payload {
            service: name_hash("fx"),
            kind: 1,
            offset: 0x460,
            bytes: 8,
        },
    ];
    let out = payload_table(&items);
    let k = PackageHeader::parse(&out).unwrap();
    assert_eq!(k.version(), VERSION);
    assert_eq!(k.payload_count(), 2);
    assert!(k.payloads().eq(items.iter().copied()));
    assert_eq!(k.payload(2), None);
    // a table with none has no entry
    let none = payload_table(&[]);
    assert_eq!(PackageHeader::parse(&none).unwrap().payload_count(), 0);
}

#[test]
fn a_payload_item_with_a_reserved_bit_is_refused() {
    let items = [Payload {
        service: 7,
        kind: 1,
        offset: 8,
        bytes: 4,
    }];
    let mut out = payload_table(&items);
    assert!(PackageHeader::parse(&out).is_ok());
    // the reserved half word of the item (+6 in the item, the item starts after the head and the entry head)
    out[HEAD + ENTRY_HEAD + 7] = 1;
    assert_eq!(PackageHeader::parse(&out).err(), Some(HeaderError::Count));
}

#[test]
fn the_packer_sets_the_offsets_after_the_layout() {
    let items = [
        Payload {
            service: 7,
            kind: 1,
            offset: 0,
            bytes: 4,
        },
        Payload {
            service: 7,
            kind: 2,
            offset: 0,
            bytes: 12,
        },
    ];
    let mut out = payload_table(&items);
    set_payload_offsets(&mut out, &[0x100, 0x120]).unwrap();
    assert_eq!(
        PackageHeader::parse(&out)
            .unwrap()
            .payloads()
            .map(|p| (p.offset, p.bytes))
            .collect::<Vec<_>>(),
        [(0x100, 4), (0x120, 12)]
    );
    // a wrong count is refused and changes nothing
    assert_eq!(set_payload_offsets(&mut out, &[1]), Err(HeaderError::Size));
    assert_eq!(
        PackageHeader::parse(&out)
            .unwrap()
            .payload(0)
            .unwrap()
            .offset,
        0x100
    );
    let mut empty = payload_table(&[]);
    assert_eq!(set_payload_offsets(&mut empty, &[]), Ok(()));
    assert_eq!(
        set_payload_offsets(&mut empty, &[1]),
        Err(HeaderError::Size)
    );
}
