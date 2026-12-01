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
fn two_tables_share_a_key_only_within_one_kind() {
    let a = table_with(&[
        (SERVICE_MACHINE, KIND_MACHINE, &[1, 2]),
        (SERVICE_EFFECT, KIND_EFFECT, &[3]),
    ]);
    let b = table_with(&[
        (SERVICE_MACHINE, KIND_MACHINE, &[3, 2]),
        (SERVICE_EFFECT, KIND_EFFECT, &[1]),
    ]);
    let c = table_with(&[
        (SERVICE_MACHINE, KIND_MACHINE, &[9]),
        (SERVICE_EFFECT, KIND_EFFECT, &[3]),
    ]);
    let (ka, kb, kc) = (
        PackageHeader::parse(&a).unwrap(),
        PackageHeader::parse(&b).unwrap(),
        PackageHeader::parse(&c).unwrap(),
    );
    let id = |service: u32, kind: u32, key: u32| Some(KeyId { service, kind, key });
    assert_eq!(ka.first_shared(&kb), id(SERVICE_MACHINE, KIND_MACHINE, 2));
    assert_eq!(ka.first_shared(&kc), id(SERVICE_EFFECT, KIND_EFFECT, 3));
    assert_eq!(kb.first_shared(&kc), None);
    assert_eq!(ka.first_shared(&ka), id(SERVICE_MACHINE, KIND_MACHINE, 1));
}

#[test]
fn a_reload_may_add_keys_but_not_drop_one() {
    let old = table_with(&[
        (SERVICE_MACHINE, KIND_MACHINE, &[1, 2]),
        (SERVICE_EFFECT, KIND_EFFECT, &[3]),
    ]);
    let more = table_with(&[
        (SERVICE_MACHINE, KIND_MACHINE, &[2, 1, 7]),
        (SERVICE_EFFECT, KIND_EFFECT, &[3]),
    ]);
    let drop = table_with(&[
        (SERVICE_MACHINE, KIND_MACHINE, &[1]),
        (SERVICE_EFFECT, KIND_EFFECT, &[3]),
    ]);
    // the key exists, but for another kind
    let kind = table_with(&[
        (SERVICE_MACHINE, KIND_MACHINE, &[1, 2]),
        (SERVICE_EFFECT, KIND_EFFECT, &[]),
    ]);
    let first = |o: &[u8], n: &[u8]| {
        PackageHeader::parse(o)
            .unwrap()
            .first_missing(&PackageHeader::parse(n).unwrap())
            .map(|k| (k.kind, k.key))
    };
    assert_eq!(first(&old, &old), None);
    assert_eq!(first(&old, &more), None);
    assert_eq!(first(&old, &drop), Some((KIND_MACHINE, 2)));
    assert_eq!(first(&old, &kind), Some((KIND_EFFECT, 3)));
    assert_eq!(first(&drop, &old), None);
}

#[test]
fn a_key_repeated_in_a_group_or_across_groups_of_one_kind_is_found() {
    let one = table_with(&[(SERVICE_MACHINE, KIND_MACHINE, &[1, 2, 1])]);
    let two = table_with(&[
        (SERVICE_MACHINE, KIND_MACHINE, &[1]),
        (SERVICE_EFFECT, KIND_EFFECT, &[1]),
        (SERVICE_MACHINE, KIND_MACHINE, &[2, 1]),
    ]);
    let none = table_with(&[
        (SERVICE_MACHINE, KIND_MACHINE, &[1, 2]),
        (SERVICE_EFFECT, KIND_EFFECT, &[1, 2]),
    ]);
    let first = |b: &[u8]| {
        PackageHeader::parse(b)
            .unwrap()
            .first_repeat_key()
            .map(|k| (k.kind, k.key))
    };
    assert_eq!(first(&one), Some((KIND_MACHINE, 1)));
    assert_eq!(first(&two), Some((KIND_MACHINE, 1)));
    assert_eq!(first(&none), None);
}

#[test]
fn a_key_group_is_the_service_the_local_kind_the_count_and_the_keys() {
    let keys = [0xaabb_ccddu32, 5];
    let out = table_of_groups(&[Group {
        service: 0x0102_0304,
        kind: 7,
        keys: &keys,
    }]);
    assert_eq!(out.len(), HEAD + ENTRY_HEAD + GROUP_HEAD + 8);
    assert_eq!(
        &out[HEAD + ENTRY_HEAD..HEAD + ENTRY_HEAD + GROUP_HEAD],
        &[1, 2, 3, 4, 0, 0, 0, 7, 0, 0, 0, 2]
    );
    let k = PackageHeader::parse(&out).unwrap();
    assert!(k.provides_key(0x0102_0304, 7, 5));
    assert!(!k.provides_key(0x0102_0304, 8, 5));
    assert!(!k.provides_key(0x0102_0305, 7, 5));
    // a group whose count runs past the entry is refused
    let mut bad = out.clone();
    bad[HEAD + ENTRY_HEAD + 11] = 3;
    assert_eq!(PackageHeader::parse(&bad).err(), Some(HeaderError::Size));
}

#[test]
fn keys_are_unique_per_service_kind_and_key() {
    let one = [1u32, 2];
    let two = [2u32, 3];
    let (a, b) = (name_hash("a"), name_hash("b"));
    let first = table_of_groups(&[
        Group {
            service: a,
            kind: 1,
            keys: &one,
        },
        Group {
            service: b,
            kind: 1,
            keys: &two,
        },
    ]);
    let second = table_of_groups(&[Group {
        service: b,
        kind: 1,
        keys: &one,
    }]);
    let (ka, kb) = (
        PackageHeader::parse(&first).unwrap(),
        PackageHeader::parse(&second).unwrap(),
    );
    // key 1 is in both tables, under other services; key 2 is shared only in service b
    assert_eq!(
        ka.first_shared(&kb),
        Some(KeyId {
            service: b,
            kind: 1,
            key: 2
        })
    );
    assert_eq!(kb.first_shared(&ka), ka.first_shared(&kb));
    // the same key under two services is no repeat; under one (service, kind) in two groups it is
    assert_eq!(ka.first_repeat_key(), None);
    let twice = table_of_groups(&[
        Group {
            service: a,
            kind: 1,
            keys: &one,
        },
        Group {
            service: a,
            kind: 1,
            keys: &two,
        },
    ]);
    assert_eq!(
        PackageHeader::parse(&twice).unwrap().first_repeat_key(),
        Some(KeyId {
            service: a,
            kind: 1,
            key: 2
        })
    );
    // a reload that moves a key to another service drops it
    assert_eq!(
        ka.first_missing(&kb),
        Some(KeyId {
            service: a,
            kind: 1,
            key: 1
        })
    );
}

#[test]
fn the_generated_service_of_a_kind_is_the_one_a_key_group_names() {
    let t = Table {
        groups: &[
            Group {
                service: crate::SERVICE_MACHINE,
                kind: KIND_MACHINE,
                keys: &[1],
            },
            Group {
                service: crate::SERVICE_LFO_SHAPE,
                kind: KIND_LFO_SHAPE,
                keys: &[2],
            },
        ],
        ..Table::default()
    };
    let out = written(&t);
    let k = PackageHeader::parse(&out).unwrap();
    let g = k.group_ref(0).unwrap();
    assert_eq!((g.service, g.kind), (name_hash("machines"), KIND_MACHINE));
    let g = k.group_ref(1).unwrap();
    assert_eq!((g.service, g.kind), (name_hash("lfo"), KIND_LFO_SHAPE));
    let lfo = name_hash("lfo");
    assert!(k.provides_key(lfo, KIND_LFO_SHAPE, 2) && !k.provides_key(lfo, KIND_LFO_SHAPE, 1));
}
