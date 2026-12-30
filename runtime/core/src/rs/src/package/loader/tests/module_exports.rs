//! A content module (role 0) that carries `EXPORTS` items: plain data a service looks up by name, never published or linked.
use super::*;
use crate::package::reload::Change;
use dkheader::{name_hash, Pair, Table};

const SHARED: &str = "dk_modexp_shared";

/// A module file named `name` whose header table holds only `exports`, with `bss` bytes of bss after its 32-byte image.
fn module_with_exports(name: u8, exports: &[Pair], bss: u32) -> Vec<u8> {
    module_with_exports_tagged(name, exports, bss, None)
}

/// Like `module_with_exports`, with the tag of the first table entry replaced by `retag`: the table of an old packer, which the writer of today cannot produce.
fn module_with_exports_tagged(name: u8, exports: &[Pair], bss: u32, retag: Option<u16>) -> Vec<u8> {
    let table = Table {
        exports,
        ..Default::default()
    };
    let mut v = module_file();
    v.truncate(v.len() - 8);
    let at = v.len();
    v.resize(at + dkheader::table_size(&table), 0);
    dkheader::write_table(&table, &mut v[at..]).unwrap();
    if let Some(t) = retag {
        // the first entry follows the 8-byte table head
        v[at + 8..at + 10].copy_from_slice(&t.to_be_bytes());
    }
    let n = (v.len() - at) as u32;
    put(&mut v, dkheader::H_REG_SIZE, n);
    put(&mut v, dkheader::H_BSS, bss);
    v[dkheader::H_NAME as usize] = name;
    seal(&mut v);
    v
}

/// The load of the file at `path` into selection index `k` in the boot phase: what `booted` does, with the result returned.
unsafe fn load_at_boot(l: &mut Fake, k: usize, path: &[u8]) -> i32 {
    l.phase = Phase::Boot;
    crate::package::boot_idx::set(k as u32);
    let staged = l.m.stage(path.as_ptr()).unwrap();
    let file = core::slice::from_raw_parts(staged.ptr, staged.size as usize).to_vec();
    l.capture(k, &file);
    l.tables.set_accepted(k, true);
    let r = l.load(path.as_ptr());
    crate::package::boot_idx::set(u32::MAX);
    r
}

/// `header_items` of module `at` for `EXPORTS` is the items of `exports`, byte for byte.
fn assert_exports_kept(l: &Fake, at: u32, exports: &[Pair]) {
    let table = Table {
        exports,
        ..Default::default()
    };
    let mut bytes = vec![0u8; dkheader::table_size(&table)];
    dkheader::write_table(&table, &mut bytes).unwrap();
    let want = dkheader::PackageHeader::parse(&bytes)
        .unwrap()
        .items(dkheader::tag::EXPORTS)
        .unwrap()
        .1
        .to_vec();
    let mut out = [0u8; 64];
    assert_eq!(
        l.header_items(at, dkheader::tag::EXPORTS, &mut out),
        Ok(exports.len())
    );
    assert_eq!(&out[..want.len()], &want[..]);
}

#[test]
fn a_content_module_with_exports_loads_and_commits_at_boot() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let ex = [
            Pair {
                a: name_hash("dk_modexp_one"),
                b: 8,
            },
            Pair {
                a: name_hash("dk_modexp_two"),
                b: 16,
            },
        ];
        let mut l = loader_of(Init::Ok, module_with_exports(b'a', &ex, 0));
        l.reset_plan();
        assert_eq!(load_at_boot(&mut l, 0, PATH), OK);
        assert_eq!(crate::package::records::module(0).used, 1);
        assert_eq!(l.r.log, vec![Ev::Add(0)]);
        assert_exports_kept(&l, 0, &ex);
    }
}

#[test]
fn the_size_of_a_loaded_modules_record_is_its_image_and_its_bss_and_not_the_record_behind_them() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let ex = [Pair {
            a: name_hash(SHARED),
            b: 8,
        }];
        let mut l = loader_of(Init::Ok, module_with_exports(b'a', &ex, 16));
        l.reset_plan();
        assert_eq!(load_at_boot(&mut l, 0, PATH), OK);
        // 32 bytes of image and 16 of bss: what `package_attach` gives the services as the extent
        assert_eq!(crate::package::records::module(0).size, 32 + 16);
    }
}

#[test]
fn a_content_module_with_exports_loads_live_and_again_on_reload() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let boot = [Pair {
            a: name_hash("dk_modexp_boot"),
            b: 8,
        }];
        let live = [Pair {
            a: name_hash("dk_modexp_live"),
            b: 12,
        }];
        let reloaded = [Pair {
            a: name_hash("dk_modexp_boot"),
            b: 16,
        }];
        let mut l = loader_of(Init::Ok, module_with_exports(b'a', &boot, 0));
        l.m.files.insert(
            PATH_B[..PATH_B.len() - 1].to_vec(),
            module_with_exports(b'b', &live, 0),
        );
        l.reset_plan();
        assert_eq!(load_at_boot(&mut l, 0, PATH), OK);
        l.phase = Phase::Closed;
        let mut rt = adopt(&mut l, &[0]);
        assert_eq!(rt.live_load(4, PATH_B.as_ptr()), OK);
        assert_eq!(crate::package::records::module(4).used, 1);
        assert_exports_kept(&l, 4, &live);
        l.m.files.insert(
            PATH[..PATH.len() - 1].to_vec(),
            module_with_exports(b'a', &reloaded, 0),
        );
        assert_eq!(l.reload_check(0, PATH.as_ptr()), OK);
        assert_eq!(rt.unload(0), Change::Over(OK));
        assert_eq!(rt.reload_load(0, PATH.as_ptr()), OK);
        row_loaded(0);
        assert_eq!(crate::package::records::module(0).used, 1);
        assert_exports_kept(&l, 0, &reloaded);
        assert_exports_kept(&l, 4, &live);
    }
}

#[test]
fn two_content_modules_exporting_the_same_name_load_and_publish_nothing() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let ex = [Pair {
            a: name_hash(SHARED),
            b: 8,
        }];
        let mut l = loader_of(Init::Ok, module_with_exports(b'a', &ex, 0));
        l.m.files.insert(
            PATH_B[..PATH_B.len() - 1].to_vec(),
            module_with_exports(b'b', &ex, 0),
        );
        let mut user = consumer_file_with_import(&Table::default(), SHARED.as_bytes());
        user[dkheader::H_NAME as usize] = b'c';
        seal(&mut user);
        l.m.files.insert(PATH_C[..PATH_C.len() - 1].to_vec(), user);
        l.reset_plan();
        assert_eq!(load_at_boot(&mut l, 0, PATH), OK);
        assert_eq!(load_at_boot(&mut l, 1, PATH_B), OK);
        assert_eq!(
            (
                crate::package::records::module(0).used,
                crate::package::records::module(1).used
            ),
            (1, 1)
        );
        assert_eq!(l.exports.count(), 0);
        assert_eq!(l.exports.resolve(name_hash(SHARED)), None);
        assert_eq!(load_at_boot(&mut l, 2, PATH_C), E_IMPORT);
        assert_exports_kept(&l, 0, &ex);
        assert_exports_kept(&l, 1, &ex);
    }
}

/// A module file that `file` replaces at `PATH` is refused with `want`, leaving the loader as it was: no block, no record, no export, and a plain module loads after it.
unsafe fn assert_refused_and_clean(file: Vec<u8>, want: i32, what: &str) {
    let mut l = loader_of(Init::Ok, file);
    l.reset_plan();
    assert_eq!(load_at_boot(&mut l, 0, PATH), want, "{what}");
    assert!(l.m.live.is_empty(), "{what}: every block is free");
    assert_eq!(
        crate::package::records::module(0).used,
        0,
        "{what}: no record"
    );
    assert_eq!(l.exports.count(), 0, "{what}: nothing published");
    l.m.files
        .insert(PATH[..PATH.len() - 1].to_vec(), module_file());
    assert_eq!(load_at_boot(&mut l, 0, PATH), OK, "{what}: the next load");
}

#[test]
fn a_content_module_export_outside_its_image_and_bss_is_refused_and_leaves_the_loader_as_it_was() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let outside = [Pair {
            a: name_hash(SHARED),
            b: 32 + 16,
        }];
        assert_refused_and_clean(
            module_with_exports(b'a', &outside, 16),
            E_FORMAT,
            "past image and bss",
        );
    }
}

/// The flag bits of a service's export are above any image offset, so a flagged value is out of range and the range check refuses it: this is that check, bits 31 and 30 included.
#[test]
fn a_content_module_export_value_with_bit_31_or_30_is_out_of_range_and_refused() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        for (flag, what) in [
            (dkheader::EXPORT_BOUND, "bit 31"),
            (dkheader::EXPORT_QUERY, "bit 30"),
        ] {
            let flagged = [Pair {
                a: name_hash(SHARED),
                b: 8 | flag,
            }];
            assert_refused_and_clean(module_with_exports(b'a', &flagged, 0), E_FORMAT, what);
        }
    }
}

#[test]
fn a_content_module_with_more_than_exports_max_exports_is_refused_and_leaves_the_loader_as_it_was()
{
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let many: Vec<Pair> = (0..=crate::package::loader::exports::EXPORTS_MAX)
            .map(|i| Pair {
                a: name_hash(&format!("dk_modexp_{i}")),
                b: 8,
            })
            .collect();
        assert_refused_and_clean(
            module_with_exports(b'a', &many, 0),
            E_FORMAT,
            "EXPORTS_MAX + 1",
        );
    }
}

#[test]
fn a_content_module_with_a_retired_shortcut_tag_is_refused_at_boot_and_leaves_the_loader_as_it_was()
{
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        for retired in [19u16, 20] {
            let item = [Pair {
                a: name_hash(SHARED),
                b: 8,
            }];
            assert_refused_and_clean(
                module_with_exports_tagged(b'a', &item, 0, Some(retired)),
                E_FORMAT,
                &format!("tag {retired}"),
            );
        }
    }
}
