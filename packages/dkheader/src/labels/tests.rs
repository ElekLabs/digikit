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
fn a_label_is_a_pool_name_and_four_printable_characters() {
    let l = Label {
        name: 0x0a0b_0c0d,
        text: *b"DSP ",
    };
    let out = written(&Table {
        labels: &[l],
        ..Table::default()
    });
    assert_eq!(out.len(), HEAD + ENTRY_HEAD + LABEL_BYTES);
    assert_eq!(
        &out[HEAD + ENTRY_HEAD..],
        &[0x0a, 0x0b, 0x0c, 0x0d, b'D', b'S', b'P', b' ']
    );
    let k = PackageHeader::parse(&out).unwrap();
    assert!(k.labels().eq([l]));
    // a control character and a byte above the tilde are refused, at write and at parse
    for bad in [0x1fu8, 0x7f, 0xe9] {
        let mut buf = [0u8; 64];
        let t = Table {
            labels: &[Label {
                text: [b'A', bad, b'B', b'C'],
                ..l
            }],
            ..Table::default()
        };
        assert_eq!(write_table(&t, &mut buf), Err(HeaderError::Count));
        let mut parsed = out.clone();
        parsed[HEAD + ENTRY_HEAD + 5] = bad;
        assert_eq!(
            PackageHeader::parse(&parsed).err(),
            Some(HeaderError::Count)
        );
    }
}
