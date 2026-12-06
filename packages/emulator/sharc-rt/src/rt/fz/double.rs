//! Checked 64-bit add, subtract and multiply for genuine doubles (the SHARC+
//! 64-bit float unit), exact for denormals with FPCR.FZ set.
//!
//! The shared `fadd`, `fsub` and `fmul` of `rt.rs` serve the 32-bit float
//! emulation too, where every operand is zero or at least 2^-126 (the f32
//! flush), so no result can reach the f64 denormal range and FZ cannot change
//! one; they carry no check. A 64-bit operand can be a denormal double, which
//! FZ would read as zero: these helpers look at the result and, only when it
//! is small enough to matter, repeat the op with FZ clear.

use super::super::{Int, scalbn};
use super::{Suspend, active};

const SIGN64: u64 = 1 << 63;

/// True when a double result is outside the range the native op is exact for
/// under FPCR.FZ, which is when its square is zero, denormal or NaN: the
/// result is zero, denormal or below about 2^-511 in magnitude, or NaN. One
/// multiply and one compare, with no constant held in a register.
///
/// Why that range is enough. A flushed denormal operand moves a sum or
/// difference only when the result is below half an ulp of the denormal's
/// size, about 2^-1022; a result at or above 2^-969 has an ulp whose half
/// exceeds every denormal, so it rounds the same either way, and everything
/// this test passes is at or above 2^-511. A product with a flushed operand is
/// zero or NaN. A flushed denormal result reads as zero. Overflow to infinity
/// is the same with and without FZ.
#[inline(always)]
fn special(r: f64) -> bool {
    !(r * r > 0.0)
}

/// The op again with FZ clear: the operands and the result pass through
/// `black_box` inside the scope, so the compiler cannot move the arithmetic
/// before the FPCR write or after the restore.
#[inline(always)]
fn exact(a: f64, b: f64, op: fn(f64, f64) -> f64) -> f64 {
    let _g = Suspend::enter();
    std::hint::black_box(op(std::hint::black_box(a), std::hint::black_box(b)))
}

/// A result the range check sent here (cold): the op again with FZ clear, and
/// the NaN the host leaves when an operand is one. `r` is the native result,
/// kept when FZ is not in use.
#[cold]
#[inline(never)]
fn slow(a: f64, b: f64, r: f64, op: fn(f64, f64) -> f64) -> f64 {
    let r = if active() { exact(a, b, op) } else { r };
    if r.is_nan() {
        super::super::nan_order(a, b, r)
    } else {
        r
    }
}

/// The bits of a double, read through an opaque instruction on AArch64: LLVM
/// turns an integer test of the bits into a float compare, which under FZ
/// reads a denormal as zero. Elsewhere there is no FZ.
#[inline(always)]
fn bits(x: f64) -> u64 {
    #[cfg(target_arch = "aarch64")]
    {
        let bits: u64;
        // SAFETY: a register move, no memory access.
        unsafe {
            core::arch::asm!("fmov {0}, {1:d}", out(reg) bits, in(vreg) x,
                options(pure, nomem, nostack, preserves_flags))
        };
        bits
    }
    #[cfg(not(target_arch = "aarch64"))]
    x.to_bits()
}

#[inline(always)]
pub(crate) fn is_zero(x: f64) -> bool {
    bits(x) << 1 == 0
}

/// 64-bit add.
#[inline(always)]
pub fn dadd(a: f64, b: f64) -> f64 {
    let r = a + b;
    if special(r) && !(is_zero(r) && ((is_zero(a) & is_zero(b)) | (bits(a) ^ bits(b) == SIGN64))) {
        return slow(a, b, r, |a, b| a + b);
    }
    r
}

/// 64-bit subtract.
#[inline(always)]
pub fn dsub(a: f64, b: f64) -> f64 {
    let r = a - b;
    if special(r) && !(is_zero(r) && ((is_zero(a) & is_zero(b)) | (bits(a) == bits(b)))) {
        return slow(a, b, r, |a, b| a - b);
    }
    r
}

/// 64-bit multiply.
#[inline(always)]
pub fn dmul(a: f64, b: f64) -> f64 {
    let r = a * b;
    if special(r) && !(is_zero(r) && (is_zero(a) | is_zero(b))) {
        return slow(a, b, r, |a, b| a * b);
    }
    r
}

/// 64-bit scalbn (x * 2^n rounded once) for genuine doubles, exact for a
/// denormal operand or result with FPCR.FZ set. A result at or above 2^-511 in
/// magnitude is exact natively: no step of `scalbn` is then denormal, because
/// the steps that scale down by 2^-969 leave an intermediate above 2^-458. A
/// zero result is exact only when the operand is zero (a denormal operand
/// reads as zero and flushes the whole product).
#[inline(always)]
pub fn dscalb(x: f64, n: Int) -> f64 {
    let r = scalbn(x, n);
    if special(r) && !(is_zero(r) && is_zero(x)) {
        return slow_scalb(x, n, r);
    }
    r
}

#[cold]
#[inline(never)]
fn slow_scalb(x: f64, n: Int, r: f64) -> f64 {
    if active() {
        let _g = Suspend::enter();
        std::hint::black_box(scalbn(std::hint::black_box(x), n))
    } else {
        r
    }
}

/// Order of two doubles that are not NaN: -1, 0 or 1. Read from the bits
/// (sign-magnitude to an ordered integer), so a denormal compares as itself
/// and not as the zero FZ reads it as; the two zeros are equal.
#[inline(always)]
pub fn dcmp(a: f64, b: f64) -> Int {
    fn key(x: f64) -> u64 {
        let b = bits(x);
        if b & SIGN64 != 0 { !b } else { b | SIGN64 }
    }
    debug_assert!(!a.is_nan() && !b.is_nan(), "dcmp: the caller excludes NaN");
    if is_zero(a) && is_zero(b) {
        return 0;
    }
    let (ka, kb) = (key(a), key(b));
    (ka > kb) as Int - (ka < kb) as Int
}

#[cfg(all(test, target_arch = "aarch64"))]
mod tests;
