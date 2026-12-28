//! Small made-up programs through `Engine::step`. Encodings are the public
//! ISA's (tools/sharc_dev/sharc_lowergen_programs.py `enc`).

use super::{StoreLog, numbered};
use crate::Engine;
use crate::rt::{Int, V};
use crate::tests_gen::{DATA, engine_cfg};

/// `DM(I2, M3) = 0x11223344` (Type16a).
const IMM: [u16; 3] = [0x94c0, 0x1122, 0x3344];
/// `DM(I2, M3) = R4` (Type3a).
const STORE_R4: [u16; 3] = [0x54fe, 0x8200, 0x0000];
/// `DM(DATA + 0x41) = R4 (BW)` (Type14d).
const BYTE_R4: [u16; 3] = [0x1b04, 0x0025, 0xf041];
const PEYEN: u32 = 1 << 21;

/// The engine over PARCELS, I2 = DATA, M3 = 0, R4 and S4 set.
fn engine(parcels: &[u16], mode1: u32) -> Engine {
    let mut e = engine_cfg(parcels, mode1, 1, false, 0);
    e.s.r[16 + 2] = V::c(DATA as Int);
    e.s.r[32 + 3] = V::c(0);
    e.s.r[4] = V::c(0xaabb_ccdd);
    e.s.r[80 + 4] = V::c(0x5566_7788);
    e
}

/// Step N instructions of E with a log made from the specs; the rows without
/// the icount column.
fn log(
    name: &str,
    e: &mut Engine,
    n: u32,
    (pcs, addrs, window, limit): (&str, Option<&str>, Option<&str>, Option<&str>),
) -> Vec<String> {
    let path = std::env::temp_dir().join(format!("storelog-{}-{name}.csv", std::process::id()));
    let made = StoreLog::create(&path, pcs, addrs, window, limit).unwrap();
    e.storelog = Some(Box::new(made));
    assert_eq!(e.step(n), n, "{:?}", e.halt);
    e.storelog = None;
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    text.lines()
        .skip(1)
        .map(|l| {
            if l.starts_with('#') {
                return l.to_string();
            }
            let mut f: Vec<&str> = l.split(',').collect();
            f.remove(1);
            f.join(",")
        })
        .collect()
}

const ALL: (&str, Option<&str>, Option<&str>, Option<&str>) = ("all", None, None, None);

/// The canonical address of DATA + OFFSET, as a row names it.
fn at(e: &Engine, offset: u32) -> String {
    format!("{:#x}", e.s.mem.canonical_of(DATA + offset))
}

fn old_word(e: &Engine, offset: u32) -> String {
    let v = e.peek((DATA + offset) as u64, 4).unwrap().unwrap();
    format!("{v:#010x}")
}

#[test]
fn a_store_and_the_same_value_again() {
    let mut e = engine(&[IMM, IMM].concat(), 0);
    let (a, old) = (at(&e, 0), old_word(&e, 0));
    let rows = log("same", &mut e, 2, ALL);
    assert_eq!(
        rows,
        [
            format!("1,0x0,{a},4,{old},0x11223344"),
            format!("2,0x3,{a},4,0x11223344,0x11223344"),
        ]
    );
}

#[test]
fn a_simd_pair_is_two_rows() {
    let mut e = engine(&STORE_R4, PEYEN);
    let (a, b) = (at(&e, 0), at(&e, 4));
    let (old_a, old_b) = (old_word(&e, 0), old_word(&e, 4));
    let rows = log("simd", &mut e, 1, ALL);
    assert_eq!(
        rows,
        [
            format!("1,0x0,{a},4,{old_a},0xaabbccdd"),
            format!("2,0x0,{b},4,{old_b},0x55667788"),
        ]
    );
}

#[test]
fn a_byte_store_has_width_one() {
    let mut e = engine(&BYTE_R4, 0);
    let a = at(&e, 0x41);
    let old = e.peek((DATA + 0x41) as u64, 1).unwrap().unwrap();
    let rows = log("byte", &mut e, 1, ALL);
    assert_eq!(rows, [format!("1,0x0,{a},1,{old:#04x},0xdd")]);
}

/// An engine over PARCELS with the word at MMR an MMR.
fn with_mmr(parcels: &[u16]) -> Engine {
    let mut e = engine(parcels, 0);
    e.s.named_mmrs = vec![MMR];
    e.s.set_mmr_windows();
    e
}

const MMR: u32 = 0x3100_1000;

#[test]
fn an_mmr_write_names_a_direct_address() {
    // `DM(0x31001000) = R4` (Type14a).
    let mut e = with_mmr(&[0x1104, 0x3100, 0x1000]);
    let rows = log("mmr", &mut e, 1, ALL);
    assert_eq!(rows, ["1,0x0,MMR@0x31001000,,,"]);
}

#[test]
fn an_mmr_write_names_the_index_before_a_post_modify() {
    // `DM(I2, M3) = 0x11223344` with M3 = 1: I2 has moved after the step.
    let mut e = with_mmr(&IMM);
    e.s.r[16 + 2] = V::c(MMR as Int);
    e.s.r[32 + 3] = V::c(1);
    let rows = log("mmr-post", &mut e, 1, ALL);
    assert_ne!(e.s.r[16 + 2].b, MMR);
    assert_eq!(rows, ["1,0x0,MMR@0x31001000,,,"]);
}

#[test]
fn each_engine_of_a_process_has_its_own_file() {
    let path = std::path::Path::new("logs/storelog.csv");
    assert_eq!(numbered(path, 0), path);
    assert_eq!(
        numbered(path, 2),
        std::path::Path::new("logs/storelog-2.csv")
    );
}

#[test]
fn window_ranges_and_limit_select_rows() {
    let program = [IMM, IMM, IMM].concat();
    let pick = |name, spec| log(name, &mut engine(&program, 0), 3, spec).len();
    assert_eq!(pick("pc", ("0x3-0x6", None, None, None)), 2);
    assert_eq!(pick("window", ("all", None, Some("1:1"), None)), 1);
    let here = format!("{:#x}", DATA + 3);
    assert_eq!(pick("addr", ("all", Some(&here), None, None)), 3);
    assert_eq!(
        pick("elsewhere", ("all", Some("0x100-0x200"), None, None)),
        0
    );
    let cut = log(
        "limit",
        &mut engine(&program, 0),
        3,
        ("all", None, None, Some("1")),
    );
    assert_eq!(cut.len(), 2, "{cut:?}");
    assert!(cut[1].starts_with("#limit"), "{cut:?}");
}

/// The log leaves what the run computes alone, and the idle probe is not left set.
#[test]
fn logging_does_not_change_the_run() {
    let program = [IMM, STORE_R4].concat();
    let mut plain = engine(&program, 0);
    assert_eq!(plain.step(2), 2);
    let mut logged = engine(&program, 0);
    log("same-run", &mut logged, 2, ALL);
    let word = |e: &Engine| e.s.mem.read_le(e.s.mem.canonical_of(DATA), 4);
    assert_eq!(word(&plain), word(&logged));
    assert_eq!(plain.s.icount, logged.s.icount);
    assert!(logged.s.probe.is_none());
}
