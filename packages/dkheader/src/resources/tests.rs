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
fn a_resource_item_is_24_bytes_in_the_order_of_the_format() {
    let r = Resource {
        name: 0x0102_0304,
        limit: 0x0506_0708,
        limit_src: limit_src::PROFILE,
        aggregate: aggregate::MAX,
        scale_src: scale_src::PROFILE,
        limit_kind: limit_kind::PHYSICAL,
        scale: 0x1112_1314,
        draws_owner: 0x2122_2324,
        draws_name: 0x3132_3334,
    };
    let out = written(&Table {
        resources: &[r],
        ..Table::default()
    });
    assert_eq!(out.len(), HEAD + ENTRY_HEAD + RESOURCE_BYTES);
    assert_eq!(
        &out[HEAD + ENTRY_HEAD..],
        &[
            1, 2, 3, 4, 5, 6, 7, 8, 1, 1, 1, 1, 0x11, 0x12, 0x13, 0x14, 0x21, 0x22, 0x23, 0x24,
            0x31, 0x32, 0x33, 0x34
        ]
    );
    let k = PackageHeader::parse(&out).unwrap();
    assert_eq!(k.resource(0), Some(r));
    assert_eq!(k.resource(1), None);
    // every limit source, kind, aggregate and scale source the format defines is accepted; the first above each is refused, at write and at parse
    for limit_src in 0..=limit_src::TABLE {
        for limit_kind in 0..=limit_kind::SLOTS {
            let ok = Resource {
                limit_src,
                limit_kind,
                ..resource("x")
            };
            written(&Table {
                resources: &[ok],
                ..Table::default()
            });
        }
    }
    let bad = [
        Resource {
            limit_src: limit_src::TABLE + 1,
            ..r
        },
        Resource {
            aggregate: aggregate::MAX + 1,
            ..r
        },
        Resource {
            scale_src: scale_src::NONE + 1,
            ..r
        },
        Resource {
            limit_kind: limit_kind::SLOTS + 1,
            ..r
        },
    ];
    for (i, b) in bad.iter().enumerate() {
        let mut buf = [0u8; 64];
        assert_eq!(
            write_table(
                &Table {
                    resources: &[*b],
                    ..Table::default()
                },
                &mut buf
            ),
            Err(HeaderError::Count),
            "write {i}"
        );
        let mut parsed = out.clone();
        parsed[HEAD + ENTRY_HEAD + 8 + i] = 4;
        assert_eq!(
            PackageHeader::parse(&parsed).err(),
            Some(HeaderError::Count),
            "parse {i}"
        );
    }
}
