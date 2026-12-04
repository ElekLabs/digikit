//! The native operation plus the cheap check (`add_bits`, `mul_bits`) under
//! FPCR.FZ is bit-exact against the portable reference of the SHARC rules
//! (denormal operands read as zero, a product below `2**-126 - 2**-151` is
//! returned as a zero), over the special values and a biased random sample.
use super::*;
use crate::rt::bnd::fast_diff::{Rng, pair, specials_f32};
use std::collections::BTreeMap;

fn kind(b: u32) -> &'static str {
    let e = (b >> 23) & 0xFF;
    let m = b & 0x7F_FFFF;
    match (e, m) {
        (0, 0) => "zero",
        (0, _) => "denorm",
        (255, 0) => "inf",
        (255, _) => "nan",
        (1, 0) => "minnormal",
        _ => "normal",
    }
}

fn flush(b: u32) -> f32 {
    if b & 0x7F80_0000 == 0 {
        f32::from_bits(b & 0x8000_0000)
    } else {
        f32::from_bits(b)
    }
}

/// Reference bits of a+b / a-b / a*b by the SHARC rules, None for NaN cases.
fn reference(op: u8, ab: u32, bb: u32) -> Option<u32> {
    let (a, b) = (flush(ab) as f64, flush(bb) as f64);
    if a.is_nan() || b.is_nan() {
        return None;
    }
    let raw = match op {
        0 => a + b,
        1 => a - b,
        _ => a * b,
    };
    if raw.is_nan() {
        return None;
    }
    let cut = 2f64.powi(-126) - 2f64.powi(-151);
    if raw != 0.0 && raw.abs() < cut {
        return Some(if raw < 0.0 { 0x8000_0000 } else { 0 });
    }
    Some((raw as f32).to_bits())
}

fn run(name: &str, extra: u64, cases: u64) -> usize {
    let old = read_fpcr();
    write_fpcr(old | extra);
    let mut mism: BTreeMap<String, (u64, String)> = BTreeMap::new();
    let (mut exact, mut fast, mut slow_taken, mut total) = (0u64, 0u64, 0u64, 0u64);
    let mut rng = Rng(0x1234_5678_9ABC_DEF1);
    let mut cases_v: Vec<(u32, u32)> = Vec::new();
    let sp = specials_f32();
    for &a in &sp {
        for &b in &sp {
            cases_v.push((a, b));
        }
    }
    let nspec = cases_v.len() as u64;
    let mut i = 0u64;
    loop {
        let (ab, bb) = if (i as usize) < cases_v.len() {
            cases_v[i as usize]
        } else if i < nspec + cases {
            pair(&mut rng)
        } else {
            break;
        };
        i += 1;
        let (a, b) = (
            std::hint::black_box(f32::from_bits(ab)),
            std::hint::black_box(f32::from_bits(bb)),
        );
        for op in 0..3u8 {
            total += 1;
            let r = match op {
                0 => a + b,
                1 => a - b,
                _ => a * b,
            };
            let got = if op < 2 {
                add_bits(r)
            } else {
                mul_bits(r, ab, bb)
            };
            let want = reference(op, ab, bb);
            match (got, want) {
                (None, _) => slow_taken += 1,
                (Some(g), Some(w)) => {
                    fast += 1;
                    if g == w {
                        exact += 1;
                    } else {
                        let key = format!("op{op} want={} got={}", kind(w), kind(g));
                        let e = mism
                            .entry(key)
                            .or_insert((0, format!("a={ab:#x} b={bb:#x} want={w:#x} got={g:#x}")));
                        e.0 += 1;
                    }
                }
                (Some(g), None) => {
                    fast += 1;
                    let key = format!("op{op} want=NaN-case got={}", kind(g));
                    let e = mism
                        .entry(key)
                        .or_insert((0, format!("a={ab:#x} b={bb:#x} got={g:#x}")));
                    e.0 += 1;
                }
            }
        }
    }
    write_fpcr(old);
    eprintln!(
        "PROBE {name}: total={total} fast={fast} exact={exact} slow_taken={slow_taken} mismatch_classes={}",
        mism.len()
    );
    for (k, (n, ex)) in &mism {
        eprintln!("  MISMATCH {k}: {n} e.g. {ex}");
    }
    mism.len()
}

#[test]
fn native_float_under_fz_matches_the_reference() {
    let cases = std::env::var("PROBE_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2_000_000u64);
    assert_eq!(run("FZ", FPCR_FZ, cases), 0);
}
