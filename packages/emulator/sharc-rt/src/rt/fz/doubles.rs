//! The core's 64-bit float helpers keep denormal doubles exact with FPCR.FZ
//! set: operands, results, the zero a flush would return and infinity and NaN
//! operands, for every double operation, against the same helper with FZ clear.
//! Run it optimized too (`cargo test --release -p sharc-rt`): LLVM rewrites a
//! test of the bits into a float compare there, which FZ reads differently.
use super::*;
use crate::rt::{f_sqrt, fadd, fdiv, fmul, fsub};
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

fn ops(a: f64, b: f64) -> [Option<u64>; 5] {
    let (a, b) = (black_box(a), black_box(b));
    [
        Some(fadd(a, b).to_bits()),
        Some(fsub(a, b).to_bits()),
        Some(fmul(a, b).to_bits()),
        fdiv(a, b).ok().map(f64::to_bits),
        a.is_sign_positive().then(|| f_sqrt(a).to_bits()),
    ]
}

#[test]
fn double_ops_keep_denormals_under_fz() {
    let names = ["add", "sub", "mul", "div", "sqrt"];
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
            for i in 0..5 {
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
