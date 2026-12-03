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
fn a_table_of_any_other_version_is_refused_before_its_items_are_read() {
    let good = written(&Table {
        claims: &[Claim {
            owner: 1,
            resource: 2,
            count: 3,
        }],
        ..Table::default()
    });
    assert!(PackageHeader::parse(&good).is_ok());
    // versions 1 to 3 of the packers before version 4 (their USES item had 8 bytes), and a newer one
    for v in [0u16, 1, 2, 3, VERSION + 1] {
        let mut old = good.clone();
        old[4..6].copy_from_slice(&v.to_be_bytes());
        assert_eq!(
            PackageHeader::parse(&old).err(),
            Some(HeaderError::Format),
            "version {v}"
        );
    }
    // a version 3 file as its packer wrote it: 8-byte USES items
    let v3 = raw(3, &[(tag::USES, 1, &[0, 0, 0, 4, 0, 0, 0, 9])]);
    assert_eq!(PackageHeader::parse(&v3).err(), Some(HeaderError::Format));
    // the item width of version 4 is checked: the 8-byte item under the right version is a size error
    assert_eq!(
        PackageHeader::parse(&raw(VERSION, &[(tag::USES, 1, &[0, 0, 0, 4, 0, 0, 0, 9])])).err(),
        Some(HeaderError::Size)
    );
}

#[test]
fn an_old_or_empty_table_is_the_wrong_format_and_a_damaged_one_is_refused() {
    assert_eq!(PackageHeader::parse(&[]).unwrap_err(), HeaderError::Format);
    // a runtime 0.7 table starts with the machine row count, not the magic
    let old = [0u8, 2, 0, 3, 0, 4, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1];
    assert_eq!(PackageHeader::parse(&old).unwrap_err(), HeaderError::Format);
    let mut out = [0u8; 128];
    let n = write_keys((1, 0, 0), 0, &[1], &[2], &mut out).unwrap();
    assert_eq!(
        PackageHeader::parse(&out[..n - 4]).unwrap_err(),
        HeaderError::Size
    );
    let mut bad = out;
    bad[HEAD] = 1; // an unknown tag (0x0102)
    assert_eq!(
        PackageHeader::parse(&bad[..n]).unwrap_err(),
        HeaderError::Tag
    );
    let mut more = out;
    more[6..8].copy_from_slice(&5u16.to_be_bytes()); // more entries than the bytes hold
    assert!(PackageHeader::parse(&more[..n]).is_err());
    let mut many = out;
    // the machine key group's n: more keys than the entry holds
    let g = HEAD + ENTRY_HEAD + USE_BYTES + ENTRY_HEAD + 8;
    many[g..g + 4].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(PackageHeader::parse(&many[..n]).is_err());
    assert_eq!(
        write_keys((0, 0, 0), 0, &[1], &[2], &mut out[..HEAD]),
        Err(HeaderError::Size)
    );
}

#[test]
fn a_table_cut_at_any_length_is_an_error_never_a_panic() {
    let keys = [1u32, 2, 3];
    let groups = [Group::of_kind(5, 1, &keys)];
    let whole = written(&Table {
        needs: &[Need {
            service: 1,
            min_version: 2,
            hard: true,
        }],
        claims: &[Claim {
            owner: 1,
            resource: 2,
            count: 3,
        }],
        groups: &groups,
        resources: &[resource("pool")],
        labels: &[Label {
            name: 4,
            text: *b"ABCD",
        }],
        bind: &[Bind {
            site: 1,
            addr: 2,
            tramp: 3,
            stock: &[1, 2, 3],
        }],
        ..Table::default()
    });
    assert!(PackageHeader::parse(&whole).is_ok());
    for n in 0..whole.len() {
        assert!(PackageHeader::parse(&whole[..n]).is_err(), "cut at {n}");
    }
}

#[test]
fn a_key_group_holds_as_many_keys_as_fit_its_entry() {
    let keys: Vec<u32> = (1..=72).collect();
    let groups = [Group::of_kind(5, 1, &keys)];
    let whole = written(&Table {
        groups: &groups,
        ..Table::default()
    });
    let parsed = PackageHeader::parse(&whole).unwrap();
    let group = parsed.group_ref(0).unwrap();
    assert_eq!(group.keys.len(), 72);
}
