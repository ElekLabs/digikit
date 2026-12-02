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
fn a_need_flag_beyond_hard_and_platform_is_refused() {
    let t = Table {
        platform_needs: &[Need {
            service: 5,
            min_version: 1,
            hard: false,
        }],
        ..Table::default()
    };
    let mut out = written(&t);
    // flags are the third word of the item
    assert_eq!(
        &out[HEAD + ENTRY_HEAD + 8..],
        &[0, 0, 0, NEED_PLATFORM as u8]
    );
    assert!(PackageHeader::parse(&out).is_ok());
    let at = HEAD + ENTRY_HEAD + 11;
    out[at] = 4;
    assert_eq!(PackageHeader::parse(&out).err(), Some(HeaderError::Count));
}
