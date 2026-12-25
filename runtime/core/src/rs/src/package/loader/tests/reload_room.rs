//! A reload's check of the shortcut tables: a file whose tables are damaged, or that is past the limits the shortcuts hold for all modules together, is refused while the old
//! module is still whole.
use super::*;
use crate::package::bindings;
use crate::package::bindings::fixture::{action, key, lay_out, Act, Bind, ACTIONS, BINDINGS, SIZE};
use dkheader::{Pair, Table};
use dkrt_abi::binding::{BindingRow, SourceKind};

const NAMES: [&str; 8] = ["a", "b", "c", "d", "e", "f", "g", "h"];

/// The tables of a module with one action and `keys` default key bindings of it, as they stand in a file (at base 0).
fn tables(keys: u16) -> crate::package::bindings::fixture::Image {
    let actions: [Act; 1] = [action(NAMES[0], "A")];
    let bound: Vec<Bind> = (0..keys).map(|i| key(NAMES[0], 3, 10 + i)).collect();
    lay_out(0, &actions, &bound)
}

/// A module file named `a` with `tables(keys)` as its image: every pointer of the tables is relocated, as the packer records it.
fn tabled_file(keys: u16) -> Vec<u8> {
    file_of(tables(keys), keys, 0)
}

/// `tabled_file` of `image` (`tables(keys)`, damaged or not) with `bss` bytes after it.
fn file_of(image: crate::package::bindings::fixture::Image, keys: u16, bss: u32) -> Vec<u8> {
    let mut pointers = vec![];
    let action = 0x100;
    for field in [4, 8, 24, 28] {
        pointers.push(action + field);
    }
    for i in 0..u32::from(keys) {
        pointers.push(BINDINGS + 16 * i + 4);
    }
    let exports: Vec<Pair> = image
        .exports
        .chunks(8)
        .map(|item| Pair {
            a: u32::from_be_bytes(item[..4].try_into().unwrap()),
            b: u32::from_be_bytes(item[4..].try_into().unwrap()),
        })
        .collect();
    let table = Table {
        exports: &exports,
        ..Default::default()
    };
    let reloc_off = IMAGE_OFF + SIZE as usize;
    let keys_off = reloc_off + pointers.len() * 8;
    let mut v = module_file();
    v.truncate(IMAGE_OFF);
    v.resize(keys_off + dkheader::table_size(&table), 0);
    v[IMAGE_OFF..reloc_off].copy_from_slice(&image.bytes);
    for (i, off) in pointers.iter().enumerate() {
        put(&mut v, (reloc_off + i * 8) as u32, *off);
    }
    dkheader::write_table(&table, &mut v[keys_off..]).unwrap();
    put(&mut v, dkheader::H_IMAGE_SIZE, SIZE);
    put(&mut v, dkheader::H_BSS, bss);
    put(&mut v, dkheader::H_RELOC_OFF, reloc_off as u32);
    put(&mut v, dkheader::H_RELOC_N, pointers.len() as u32);
    put(&mut v, dkheader::H_IMPORT_OFF, keys_off as u32);
    put(&mut v, dkheader::H_IMPORT_N, 0);
    put(&mut v, dkheader::H_REG_OFF, keys_off as u32);
    put(
        &mut v,
        dkheader::H_REG_SIZE,
        dkheader::table_size(&table) as u32,
    );
    seal(&mut v);
    v
}

/// Another live module in record `rec` with `keys` key bindings, put in the directory as a load does.
unsafe fn other_module(rec: usize, name: &[u8], keys: u16) {
    let image = tables(keys);
    let bytes: &'static mut [u8] = image.bytes.clone().leak();
    bindings::admit(
        &crate::package::core_api::REAL_CORE,
        rec,
        name,
        core::ptr::NonNull::new(bytes.as_mut_ptr()).unwrap(),
        0,
        SIZE,
        &image.exports,
    )
    .unwrap();
    bindings::publish(rec);
}

fn keys() -> Vec<BindingRow> {
    let mut out = [BindingRow::EMPTY; 16];
    let n = bindings::rows(SourceKind::KEY.0, 0, &mut out).unwrap();
    out[..n].to_vec()
}

#[test]
fn a_reload_past_the_shortcut_limits_is_refused_while_the_old_module_still_works() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        bindings::reset();
        let mut l = loader_of(Init::Ok, tabled_file(4));
        l.reset_plan();
        booted(&mut l, 0, PATH);
        l.phase = Phase::Closed;
        // 4 of the module, 8 and 4 of others: the 16 the shortcuts hold
        other_module(1, b"b", 8);
        other_module(2, b"c", 4);
        let before = (
            keys(),
            bindings::revision(),
            records::module(0).base,
            l.m.held(),
        );
        assert_eq!(before.0.len(), 16);
        let check = |l: &mut Fake, count| {
            l.m.files
                .insert(PATH[..PATH.len() - 1].to_vec(), tabled_file(count));
            l.reload_check(0, PATH.as_ptr())
        };
        assert_eq!(check(&mut l, 5), E_TABLE_FULL);
        assert_eq!(records::module(0).used, 1);
        assert!(!l.m.log.iter().any(|e| matches!(e, Ev::Fini(..))));
        assert_eq!(
            (
                keys(),
                bindings::revision(),
                records::module(0).base,
                l.m.held()
            ),
            before
        );
        // the module's own 4 are not counted against the file that replaces them
        assert_eq!(check(&mut l, 4), OK);
        bindings::reset();
    }
}

#[test]
fn a_reload_with_damaged_shortcut_tables_is_refused_while_the_old_module_still_works() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        bindings::reset();
        let mut l = loader_of(Init::Ok, tabled_file(4));
        l.reset_plan();
        booted(&mut l, 0, PATH);
        l.phase = Phase::Closed;
        let before = (
            keys(),
            bindings::revision(),
            records::module(0).base,
            l.m.held(),
        );
        let check = |l: &mut Fake, at: u32, word: u32, bss| {
            let mut image = tables(4);
            image.put32(at, word);
            l.m.files
                .insert(PATH[..PATH.len() - 1].to_vec(), file_of(image, 4, bss));
            l.reload_check(0, PATH.as_ptr())
        };
        // an action of another kind, a binding of an unknown source, a callback past the image
        for (at, word) in [
            (ACTIONS + 12, 2),
            (BINDINGS + 8, 0x0900_0000),
            (ACTIONS + 24, SIZE),
        ] {
            assert_eq!(check(&mut l, at, word, 0), E_FORMAT);
        }
        assert!(!l.m.log.iter().any(|e| matches!(e, Ev::Fini(..))));
        assert_eq!(
            (
                keys(),
                bindings::revision(),
                records::module(0).base,
                l.m.held()
            ),
            before
        );
        // what the placed image has and the file does not: a callback at its first byte, and a string in its bss
        assert_eq!(check(&mut l, ACTIONS + 24, 0, 0), OK);
        assert_eq!(check(&mut l, ACTIONS + 8, SIZE, 4), OK);
        bindings::reset();
    }
}
