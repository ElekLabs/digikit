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
fn the_machine_and_effect_writer_gives_the_accessors_the_old_table_had() {
    let mut out = [0xaau8; 128];
    let n = write_keys((2, 3, 4), 700, &[0x11223344, 5], &[0xdeadbeef], &mut out).unwrap();
    assert_eq!(n, keys_size((2, 3, 4), 700, 2, 1));
    let k = PackageHeader::parse(&out[..n]).unwrap();
    assert_eq!((k.machine_rows(), k.param_rows(), k.page_rows()), (2, 3, 4));
    assert_eq!(k.record_bytes(), 700);
    assert!(k.machine_keys().eq([0x11223344, 5]));
    assert!(k.fx_keys().eq([0xdeadbeef]));
    assert_eq!((k.n_machines(), k.n_fx()), (2, 1));
}

#[test]
fn a_module_that_needs_and_keeps_nothing_has_the_head_only() {
    let mut out = [0u8; 16];
    assert_eq!(write_keys((0, 0, 0), 0, &[], &[], &mut out), Ok(HEAD));
    let k = PackageHeader::parse(&out[..HEAD]).unwrap();
    assert_eq!(k.n_entries(), 0);
    assert_eq!(k.machine_rows(), 0);
    assert!(k.machine_keys().next().is_none());
}
