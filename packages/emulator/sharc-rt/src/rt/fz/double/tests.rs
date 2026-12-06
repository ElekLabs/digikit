//! The checked 64-bit helpers keep denormal doubles exact with FPCR.FZ set:
//! operands, results, the zero a flush would return and infinity and NaN
//! operands, against the same helper with FZ clear.
//! Run it optimized too (`cargo test --release -p sharc-rt`): LLVM rewrites a
//! test of the bits into a float compare there, which FZ reads differently.
use super::*;
use crate::rt::fz::{Scope, Suspend};
use crate::rt::{fadd, fdiv, fmul, fsub};
use std::hint::black_box;

fn samples() -> Vec<f64> {
    let tiny = f64::from_bits(1);
    let min_normal = f64::MIN_POSITIVE;
    let mut v = vec![
        0.0,
        tiny,
        tiny * 3.0,
        min_normal / 2.0,
        min_normal - tiny,
        min_normal,
        min_normal + tiny,
        min_normal * 3.0,
        1.0,
        1.5,
        0.5,
        2.0,
        1e-160,
        1e-154,
        1e-300,
        1e150,
        1e300,
        f64::MAX,
        f64::INFINITY,
        f64::NAN,
        // Around the exponent below which a result is looked at again, and a
        // denormal against a small normal and against a huge one.
        f64::from_bits(53 << 52),
        f64::from_bits(0x1ff << 52),
        f64::from_bits(0x200 << 52),
        f64::from_bits((0x200 << 52) - 1),
        f64::from_bits(0x1fe << 52),
        f64::from_bits(54 << 52),
        f64::from_bits(63 << 52),
        f64::from_bits((64 << 52) - 1),
        f64::from_bits(64 << 52),
        f64::from_bits((64 << 52) + 1),
        f64::from_bits(65 << 52),
        f64::from_bits((54 << 52) | 0xf_ffff_ffff_ffff),
        f64::from_bits(0x7fe0_0000_0000_0000),
        1e-290,
        1e290,
    ];
    let neg: Vec<f64> = v.iter().map(|x| -x).collect();
    v.extend(neg);
    v
}

fn ops(a: f64, b: f64) -> [u64; 3] {
    let (a, b) = (black_box(a), black_box(b));
    [
        dadd(a, b).to_bits(),
        dsub(a, b).to_bits(),
        dmul(a, b).to_bits(),
    ]
}

#[test]
fn checked_double_ops_keep_denormals_under_fz() {
    let names = ["add", "sub", "mul"];
    let sp = samples();
    let mut bad = Vec::new();
    for &a in &sp {
        for &b in &sp {
            let want = {
                let _s = Suspend::enter();
                ops(a, b)
            };
            let got = {
                let _s = Scope::enter();
                ops(a, b)
            };
            for i in 0..3 {
                if want[i] != got[i] {
                    bad.push(format!(
                        "{} a={:#x} b={:#x} want={:x?} got={:x?}",
                        names[i],
                        a.to_bits(),
                        b.to_bits(),
                        want[i],
                        got[i]
                    ));
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} mismatches, e.g. {:?}",
        bad.len(),
        &bad[..bad.len().min(4)]
    );
}

/// An f32 widened the way the 32-bit core reads it: a denormal is a zero of
/// its sign (the f32 flush), so its magnitude is 0 or at least 2^-126.
fn widened(bits: u32) -> f64 {
    let f = if bits & 0x7f80_0000 == 0 {
        f32::from_bits(bits & 0x8000_0000)
    } else {
        f32::from_bits(bits)
    };
    f as f64
}

/// The shared `fadd`, `fsub`, `fmul` and `fdiv` carry no check because every
/// 32-bit operand and result stays clear of the double denormal range: they
/// give the same bits with and without FZ for edge and random f32 operands,
/// one op deep (as the 32-bit paths use them, then round to f32).
#[test]
fn shared_helpers_on_f32_origin_operands_ignore_fz() {
    let mut v: Vec<u32> = vec![
        0,
        1,
        0x007f_ffff,
        0x0080_0000,
        0x0080_0001,
        0x3f80_0000,
        0x7f7f_ffff,
        0x7f80_0000,
        0x7fc0_0000,
        0x0000_0001,
        0x0040_0000,
    ];
    let neg: Vec<u32> = v.iter().map(|x| x | 0x8000_0000).collect();
    v.extend(neg);
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    for _ in 0..300 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        v.push((x >> 32) as u32);
        // Small exponents: the products and quotients that come closest.
        v.push(((x as u32) & 0x807f_ffff) | (((x >> 40) as u32 % 40) << 23));
    }
    let ops = |a: f64, b: f64| {
        let (a, b) = (black_box(a), black_box(b));
        let div = if a == 0.0 && b == 0.0 || b == 0.0 {
            None
        } else {
            fdiv(a, b).ok()
        };
        [
            fadd(a, b),
            fsub(a, b),
            fmul(a, b),
            (fadd(a, b)) / 2.0,
            div.unwrap_or(0.0),
        ]
        .map(|r| if r.is_nan() { u64::MAX } else { r.to_bits() })
    };
    let mut bad = 0;
    for &p in &v {
        for &q in &v {
            let (a, b) = (widened(p), widened(q));
            let want = {
                let _s = Suspend::enter();
                ops(a, b)
            };
            let got = {
                let _s = Scope::enter();
                ops(a, b)
            };
            if want != got {
                bad += 1;
            }
        }
    }
    assert_eq!(bad, 0, "{bad} operand pairs differ under FZ");
}
