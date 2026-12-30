//! `core/expansion`'s committed loader on the ColdFire core, the segment chain of `patchkit apply`: a segment's payload is copied to its address, its bss behind it is zeroed, a
//! segment with no payload is only zeroed, and nothing past either is touched. (The loader's fill records are `expansion_loader.rs`.)

mod common;

use coldfire::Cpu;
use common::Ram;
use patchkit::boot_fill;
use patchkit::link;
use patchkit::module::Library;
use std::collections::BTreeMap;
use std::path::PathBuf;

const LOADER: u32 = 0x1000;
const CHAIN: u32 = 0x2000;
const COPY_HELPER: u32 = 0x1f00;
const CLEAR_HELPER: u32 = 0x1f10;
const D1: u32 = 0x4000;
const D2: u32 = 0x5000;

#[test]
fn the_loader_copies_segments_and_zeroes_their_bss() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let Some(lib) = Library::scan_repo_or_skip(&root) else {
        return;
    };
    let dko = &lib.get("core/expansion").unwrap().objects[0];
    let externs: BTreeMap<String, u64> = [
        ("pk_segs", CHAIN),
        ("pk_copy_helper", COPY_HELPER),
        ("pk_clear_helper", CLEAR_HELPER),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), u64::from(v)))
    .collect();
    let l = link::link(dko, u64::from(LOADER), &externs).unwrap();

    let payload: Vec<u8> = (1..=16).collect();
    let mut chain = vec![];
    // (payload length, destination, total length), the payload; then a segment with no payload
    for w in [16u32, D1, 32] {
        chain.extend_from_slice(&w.to_be_bytes());
    }
    chain.extend_from_slice(&payload);
    for w in [0u32, D2, 16] {
        chain.extend_from_slice(&w.to_be_bytes());
    }
    chain.extend_from_slice(&boot_fill::END_MARK.to_be_bytes());

    let mut ram = Ram(vec![0xee; 0x10000]);
    ram.0[LOADER as usize..LOADER as usize + l.image.len()].copy_from_slice(&l.image);
    ram.0[CHAIN as usize..CHAIN as usize + chain.len()].copy_from_slice(&chain);
    for d in [D1, D2] {
        ram.0[d as usize..d as usize + 0x100].fill(0xa5);
    }
    for h in [COPY_HELPER, CLEAR_HELPER] {
        ram.0[h as usize..h as usize + 2].copy_from_slice(&[0x4e, 0x75]); // the stock helpers are `rts`
    }
    let ret = 0x3000u32;
    let mut cpu = Cpu::new();
    cpu.pc = l.symbols["pk_loader"] as u32;
    cpu.sr = 0x2700;
    cpu.a[7] = 0xf000 - 4;
    ram.0[cpu.a[7] as usize..cpu.a[7] as usize + 4].copy_from_slice(&ret.to_be_bytes());
    for _ in 0..20_000 {
        if cpu.pc == ret {
            break;
        }
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.last_exception, None);
    }
    assert_eq!(cpu.pc, ret, "the loader returns to its caller");

    let at = |a: u32, n: usize| ram.0[a as usize..a as usize + n].to_vec();
    let got1 = at(D1, 0x100);
    assert_eq!(&got1[..16], &payload[..], "the payload is copied");
    assert_eq!(&got1[16..48], &[0u8; 32][..], "its bss is zeroed");
    assert!(
        got1[48..].iter().all(|&b| b == 0xa5),
        "nothing past it is touched"
    );
    let got2 = at(D2, 0x100);
    assert!(
        got2[..16].iter().all(|&b| b == 0),
        "a segment with no payload is zeroed"
    );
    assert!(
        got2[16..].iter().all(|&b| b == 0xa5),
        "nothing past it is touched"
    );
}
