//! Native float32 under the host's flush-to-zero mode (AArch64 only).
//!
//! With FPCR.FZ set the host reads a denormal operand as a zero of the same
//! sign and flushes a tiny result to a zero of its sign, which is what the
//! SHARC+ unit does except for one sliver of products (see `mul_bits`).
//! The helpers return `None` for every case they do not prove exact (NaN,
//! infinity, the sliver); the caller then runs the portable sequence.
//!
//! Every way into the core (`Engine::step`, `exec_insn`, `fresh_call`, the
//! DMA and SPORT entries) holds a `Scope`, so on AArch64 the helpers need no
//! per-operation check. Other targets have no such mode here: `active()` is
//! false and the portable path is the only one.

#[cfg(target_arch = "aarch64")]
const FPCR_FZ: u64 = 1 << 24;

#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn read_fpcr() -> u64 {
    let v: u64;
    // SAFETY: reads a system register of this thread.
    unsafe {
        core::arch::asm!("mrs {}, fpcr", out(reg) v, options(nomem, nostack, preserves_flags))
    };
    v
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn write_fpcr(v: u64) {
    // SAFETY: writes the floating-point control register of this thread.
    unsafe {
        core::arch::asm!("msr fpcr, {}", in(reg) v, options(nomem, nostack, preserves_flags))
    };
}

/// True when the native helpers apply: the thread runs with FZ set. On AArch64
/// every core entry holds a `Scope`, so this is a constant there; the unit
/// tests read FPCR instead, which lets them run both paths.
#[inline(always)]
pub fn active() -> bool {
    #[cfg(all(target_arch = "aarch64", not(test)))]
    {
        true
    }
    #[cfg(all(target_arch = "aarch64", test))]
    {
        read_fpcr() & FPCR_FZ != 0
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        false
    }
}

/// Sets FZ on this thread while alive and restores the previous FPCR on drop
/// (nothing is written when FZ is already set).
pub struct Scope {
    #[cfg(target_arch = "aarch64")]
    saved: Option<u64>,
}

impl Scope {
    #[inline(always)]
    pub fn enter() -> Scope {
        #[cfg(target_arch = "aarch64")]
        {
            let old = read_fpcr();
            if old & FPCR_FZ == 0 {
                write_fpcr(old | FPCR_FZ);
                return Scope { saved: Some(old) };
            }
            Scope { saved: None }
        }
        #[cfg(not(target_arch = "aarch64"))]
        Scope {}
    }
}

impl Drop for Scope {
    #[inline(always)]
    fn drop(&mut self) {
        #[cfg(target_arch = "aarch64")]
        if let Some(old) = self.saved {
            write_fpcr(old);
        }
    }
}

/// Clears FZ on this thread while alive (code that needs denormals kept: the
/// FIR and IIR models, double results, the fast tier's kernels).
pub struct Suspend {
    #[cfg(target_arch = "aarch64")]
    saved: Option<u64>,
}

impl Suspend {
    #[inline(always)]
    pub fn enter() -> Suspend {
        #[cfg(target_arch = "aarch64")]
        {
            let old = read_fpcr();
            if old & FPCR_FZ != 0 {
                write_fpcr(old & !FPCR_FZ);
                return Suspend { saved: Some(old) };
            }
            Suspend { saved: None }
        }
        #[cfg(not(target_arch = "aarch64"))]
        Suspend {}
    }
}

impl Drop for Suspend {
    #[inline(always)]
    fn drop(&mut self) {
        #[cfg(target_arch = "aarch64")]
        if let Some(old) = self.saved {
            write_fpcr(old);
        }
    }
}

/// Sum or difference bits under FZ: a number result (zero included) is
/// exact; NaN and infinity return None.
#[inline(always)]
pub fn add_bits(r: f32) -> Option<u32> {
    let rb = r.to_bits();
    if rb & 0x7FFF_FFFF < 0x7F80_0000 {
        Some(rb)
    } else {
        None
    }
}

/// Product bits under FZ from the raw operand bits. A normal result is
/// exact. A zero result is exact when an operand reads as zero (exponent
/// field 0); of two nonzero operands it may be the sliver (the SHARC unit
/// returns the smallest normal where FZ returns zero) or a true underflow,
/// so it returns None. NaN and infinity return None.
#[inline(always)]
pub fn mul_bits(r: f32, a: u32, b: u32) -> Option<u32> {
    let rb = r.to_bits();
    let mag = rb & 0x7FFF_FFFF;
    if mag.wrapping_sub(0x0080_0000) < 0x7F00_0000 {
        return Some(rb);
    }
    if mag == 0 && (a & 0x7F80_0000 == 0 || b & 0x7F80_0000 == 0) {
        return Some(rb);
    }
    None
}

mod double;
pub(crate) use double::is_zero;
pub use double::{dadd, dcmp, dmul, dscalb, dsub};

#[cfg(all(test, target_arch = "aarch64"))]
mod probe;
