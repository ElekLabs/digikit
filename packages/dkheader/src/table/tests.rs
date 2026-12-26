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
fn a_table_of_every_entry_of_a_module_round_trips() {
    let k1 = [0x11223344u32, 5];
    let k2 = [0xdeadbeefu32];
    let t = Table {
        needs: &[
            Need {
                service: name_hash("machines"),
                min_version: 0x000800,
                hard: true,
            },
            Need {
                service: 7,
                min_version: 0x000801,
                hard: false,
            },
        ],
        platform_needs: &[Need {
            service: name_hash("core/usb-bulk"),
            min_version: 0x000a00,
            hard: true,
        }],
        claims: &[
            Claim {
                owner: name_hash("machines"),
                resource: name_hash("types"),
                count: 2,
            },
            Claim {
                owner: name_hash("core"),
                resource: name_hash("arena"),
                count: 4096,
            },
        ],
        groups: &[
            Group {
                service: name_hash("machines"),
                kind: 2,
                keys: &k1,
            },
            Group {
                service: name_hash("lfo"),
                kind: 1,
                keys: &k2,
            },
        ],
        payloads: &[Payload {
            service: name_hash("fx"),
            kind: 1,
            offset: 0x100,
            bytes: 8,
        }],
        ..Table::default()
    };
    let out = written(&t);
    let k = PackageHeader::parse(&out).unwrap();
    assert_eq!((k.version(), k.n_entries()), (4, 4));
    // the service needs and the platform need share the entry, told apart by bit 1 of the flags
    assert_eq!(k.count(tag::NEEDS), 3);
    assert!(k.needs().eq(t.needs.iter().copied()));
    assert!(k.platform_needs().eq(t.platform_needs.iter().copied()));
    assert!(k.claims().eq(t.claims.iter().copied()));
    assert_eq!(k.claim_of(name_hash("core"), name_hash("arena")), 4096);
    assert_eq!(k.claim_of(name_hash("core"), name_hash("types")), 0);
    let g = k.group_ref(1).unwrap();
    assert_eq!((g.service, g.kind, g.keys.len()), (name_hash("lfo"), 1, 1));
    assert!(k.keys_of_service(name_hash("machines"), 2).eq(k1));
    assert!(k.keys_of_service(name_hash("machines"), 1).next().is_none());
    assert!(k.keys_of_service(name_hash("lfo"), 2).next().is_none());
    assert!(k.payloads().eq(t.payloads.iter().copied()));
}

#[test]
fn a_table_of_every_entry_of_a_service_round_trips() {
    let t = Table {
        kinds: &[KindDecl {
            kind: 1,
            len: 24,
            entry: 0x100,
        }],
        slots: &[Slot {
            id: 1,
            flags: 2,
            entry: 0x300,
        }],
        hooks: &[Pair { a: 3, b: 4 }, Pair { a: 5, b: 6 }],
        exports: &[Pair {
            a: name_hash("lfo_set"),
            b: 0x200,
        }],
        resources: &[resource("slots"), resource("cost")],
        labels: &[Label {
            name: name_hash("slots"),
            text: *b"FX  ",
        }],
        provides: &[Pair {
            a: 0x1111,
            b: 0x000801,
        }],
        callback_order: Some(Pair { a: 0x1111, b: 450 }),
        service_imports: &[Pair { a: 3, b: 0x1111 }],
        ..Table::default()
    };
    let out = written(&t);
    let k = PackageHeader::parse(&out).unwrap();
    assert_eq!(k.n_entries(), 9);
    assert!(k.kinds().eq(t.kinds.iter().copied()));
    assert!(k.slots().eq(t.slots.iter().copied()));
    assert!(k.hooks().eq(t.hooks.iter().copied()));
    assert!(k.exports().eq(t.exports.iter().copied()));
    assert!(k.resources().eq(t.resources.iter().copied()));
    assert!(k.labels().eq(t.labels.iter().copied()));
    assert!(k.provides().eq([(0x1111, 0x000801)]));
    assert_eq!(k.words(tag::CALLBACK_ORDER, 0), Some((0x1111, 450, 0)));
    assert_eq!(k.words(tag::SERVICE_IMPORTS, 0), Some((3, 0x1111, 0)));
}

#[test]
fn every_tag_of_the_table_is_valid_and_no_other() {
    assert!(!valid_tag(0, 1));
    for t in tag::NEEDS..=tag::TAILS {
        assert!(valid_tag(t, 1), "tag {t}");
    }
    assert!(valid_tag(tag::IDENTITY, 1));
    assert!(valid_tag(tag::NAME, 1));
    assert!(!valid_tag(tag::TAILS + 1, 1));
    assert!(!valid_tag(tag::NAME + 1, 1));
    // the callback order is one item
    assert!(!valid_tag(tag::CALLBACK_ORDER, 2));
    assert!(!valid_tag(tag::IDENTITY, 2));
    assert!(!valid_tag(tag::NAME, 2));
}

#[test]
fn a_file_with_a_retired_tag_is_refused() {
    // 19 (ACTIONS) and 20 (KEY_BINDINGS) were used once and are not tags any more
    for retired in [19u16, 20] {
        let mut t = Vec::new();
        t.extend_from_slice(&MAGIC.to_be_bytes());
        t.extend_from_slice(&VERSION.to_be_bytes());
        t.extend_from_slice(&1u16.to_be_bytes());
        t.extend_from_slice(&retired.to_be_bytes());
        t.extend_from_slice(&1u16.to_be_bytes());
        t.extend_from_slice(&12u32.to_be_bytes());
        t.extend_from_slice(&[0; 12]);
        assert_eq!(PackageHeader::parse(&t).err(), Some(HeaderError::Tag));
    }
}
