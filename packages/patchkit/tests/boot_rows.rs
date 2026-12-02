//! The loader builds the free rows of the platform tables at boot (`core/expansion`, `boot_fill`): the image stores one row of each run of identical rows and a fill record, and
//! memory after the reset path (the segment chain with its fills applied) holds every row the plan records. A host test over the real ports and stock images (skipped when they are
//! absent): the loader's code itself runs in `core/expansion`'s assembly test.

use patchkit::apply;
use patchkit::firmware::Firmware;
use patchkit::live::View;
use patchkit::module::Library;
use patchkit::port::Registry;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The firmware images each device's acceptance runs (`[acceptance] firmware` of `devices/*.toml`): the images of `firmware/` whose port is in the registry.
fn acceptance_images(reg: &Registry) -> Vec<(String, Vec<u8>)> {
    let Ok(dir) = std::fs::read_dir(root().join("firmware")) else {
        return Vec::new();
    };
    let mut files: Vec<_> = dir
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "syx"))
        .collect();
    files.sort();
    let mut out = Vec::new();
    for path in files {
        let Ok(raw) = std::fs::read(&path) else {
            continue;
        };
        let Ok(fw) = Firmware::parse(&raw) else {
            continue;
        };
        let (Some(device), Some(port)) = (
            patchkit::devdata::by_syx_id(fw.device_id),
            reg.find(&fw.syx_sha256),
        ) else {
            continue;
        };
        let accepted = device.identity.acceptance.as_ref().map(|a| &a.firmware);
        if accepted == Some(&port.port.version) {
            out.push((
                path.file_name().unwrap().to_string_lossy().into_owned(),
                raw,
            ));
        }
    }
    out
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

/// Fill records in the chain behind the stock MAIN (the loader's `0xfffffffe` entries).
fn fill_records(main: &[u8], stock_len: usize) -> usize {
    let word = |at: usize| u32::from_be_bytes(main[at..at + 4].try_into().unwrap());
    let (mut at, mut n) = (stock_len, 0);
    loop {
        match word(at) {
            patchkit::boot_fill::END_MARK => return n,
            patchkit::boot_fill::FILL_MARK => {
                n += 1;
                at += 16;
            }
            len => at += 12 + len as usize,
        }
    }
}

#[test]
fn memory_after_boot_holds_every_row_the_plan_records_and_the_free_rows_are_the_vacant_row() {
    let Some(lib) = Library::scan_repo_or_skip(&root()) else {
        return;
    };
    let reg = Registry::from_dir(&root().join("ports")).unwrap();
    for (file, raw) in acceptance_images(&reg) {
        let fw = Firmware::parse(&raw).unwrap();
        let device = patchkit::devdata::by_syx_id(fw.device_id).unwrap();
        let (ids, _) = lib
            .with_requires(device.patch_set("device").unwrap())
            .unwrap();
        let a = apply::apply(&raw, &reg, &lib, &ids).unwrap();
        let stock_len = fw.section(3).unwrap().data.len();
        let patched = Firmware::parse(&a.syx).unwrap();
        let main = patched.section(3).unwrap();
        let boot = View::of(&main.data, u64::from(main.dest), stock_len).unwrap();
        assert!(
            fill_records(&main.data, stock_len) > 0,
            "{file}: the image builds no rows at boot"
        );
        assert!(!a.plan.tables.is_empty(), "{file}: no platform tables");
        for t in &a.plan.tables {
            for (ci, c) in t.columns.iter().enumerate() {
                let who = format!("{file} {} column {ci}", t.name);
                // the bytes the plan records are the bytes memory holds after the loader
                let span = unhex(&c.span_hex);
                if !span.is_empty() {
                    assert_eq!(
                        boot.read(c.span_addr, span.len() as u64).as_deref(),
                        Some(&span[..]),
                        "{who}: the span"
                    );
                }
                // the free rows (a table's rows that equal its vacant row in the plan) are among those bytes: the fill leaves them as the plan has them
                if span.is_empty() {
                    continue;
                }
                let stride = c.stride as usize;
                let at = |r: usize| -> Option<&[u8]> {
                    let o = (c.base as usize + r * stride).checked_sub(c.span_addr as usize)?;
                    span.get(o..o + stride)
                };
                if let Some(v) = c.vacant_row {
                    let vacant = at((i64::from(v)).max(0) as usize);
                    if v >= 0 {
                        let vacant = vacant.expect("the vacant row is in the span");
                        let free = (0..t.capacity as usize)
                            .filter(|&r| at(r) == Some(vacant))
                            .count();
                        let built = (0..t.capacity as usize)
                            .filter(|&r| {
                                boot.read(c.base + (r * stride) as u64, stride as u64)
                                    .as_deref()
                                    == Some(vacant)
                            })
                            .count();
                        assert_eq!(
                            built, free,
                            "{who}: rows that are the vacant row after boot"
                        );
                    }
                }
            }
        }
    }
}
