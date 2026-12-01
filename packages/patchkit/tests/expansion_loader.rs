//! `core/expansion`'s committed loader on the ColdFire core: it copies each segment, zeroes its bss, builds the rows of a fill record from the row before the hole, and returns
//! through the two stock helpers. The chain is made by `boot_fill`, the same bytes `patchkit apply` appends to MAIN.

mod common;

use coldfire::Cpu;
use common::Ram;
use patchkit::boot_fill::{self, Seg};
use patchkit::link;
use patchkit::module::Library;
use std::collections::BTreeMap;
use std::path::PathBuf;

const LOADER: u32 = 0x1000;
const CHAIN: u32 = 0x2000;
const COPY_HELPER: u32 = 0x1f00;
const CLEAR_HELPER: u32 = 0x1f10;
const EXPANSION: u32 = 0x8000;

#[test]
fn the_loader_builds_the_rows_of_a_hole_before_it_returns() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let Some(lib) = Library::scan_repo_or_skip(&root) else {
        return;
    };
    let m = lib.get("core/expansion").unwrap();
    let dko = &m.objects[0];
    let externs: BTreeMap<String, u64> = [
        ("pk_segs", CHAIN),
        ("pk_copy_helper", COPY_HELPER),
        ("pk_clear_helper", CLEAR_HELPER),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), u64::from(v)))
    .collect();
    let l = link::link(dko, u64::from(LOADER), &externs).unwrap();

    // a table of 12-byte rows: two real rows, then a run of 30 identical rows (the first stays, 29 are built), then a real row
    let row = |b: u8| [b; 12];
    let mut image: Vec<u8> = vec![];
    image.extend(row(1));
    image.extend(row(2));
    for _ in 0..30 {
        image.extend(row(0x5a));
    }
    image.extend(row(3));
    let segs = boot_fill::split(u64::from(EXPANSION), &image, 0, 12);
    assert!(segs.iter().any(|s| matches!(s, Seg::Fill { .. })));
    let mut chain = vec![];
    for s in &segs {
        s.encode(&mut chain);
    }
    chain.extend_from_slice(&boot_fill::END_MARK.to_be_bytes());

    let mut ram = Ram(vec![0xee; 0x10000]);
    ram.0[LOADER as usize..LOADER as usize + l.image.len()].copy_from_slice(&l.image);
    ram.0[CHAIN as usize..CHAIN as usize + chain.len()].copy_from_slice(&chain);
    // the stock helpers are `rts`
    for h in [COPY_HELPER, CLEAR_HELPER] {
        ram.0[h as usize..h as usize + 2].copy_from_slice(&[0x4e, 0x75]);
    }
    let ret = 0x3000u32;
    let mut cpu = Cpu::new();
    cpu.pc = l.symbols["pk_loader"] as u32;
    cpu.sr = 0x2700;
    cpu.a[7] = 0xf000;
    // `jsr pk_loader` returns here
    cpu.a[7] -= 4;
    ram.0[cpu.a[7] as usize..cpu.a[7] as usize + 4].copy_from_slice(&ret.to_be_bytes());
    for _ in 0..20_000 {
        if cpu.pc == ret {
            break;
        }
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.last_exception, None);
    }
    assert_eq!(cpu.pc, ret, "the loader returns to its caller");
    assert_eq!(
        &ram.0[EXPANSION as usize..EXPANSION as usize + image.len()],
        &image[..],
        "memory after the loader is the whole table"
    );
}
