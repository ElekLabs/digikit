//! The segment chain behind the loader that MAIN's reset hook calls: the first segment carries the patch record.

use crate::error::*;

/// The chain's marker for a fill record (`len` word): `[0xfffffffe][dest][row bytes][hole bytes]`.
pub const FILL_MARK: u32 = 0xffff_fffe;
/// The chain's end marker.
pub const END_MARK: u32 = u32::MAX;

/// The segment chain behind the loader the reset hook calls: `(dest, payload, bss)` each (fill records are skipped), empty when the
/// MAIN OS is not hooked. The chain must end exactly at the end of the image.
pub fn read_segments(main: &[u8], base: u64) -> Result<Vec<(u64, Vec<u8>, u64)>> {
    const HOOK: u64 = 0x4000_053e;
    let at = |a: u64, n: usize| -> Result<&[u8]> {
        let o = a.checked_sub(base).map(|o| o as usize);
        match o {
            Some(o) if o + n <= main.len() => Ok(&main[o..o + n]),
            _ => Err(err!("MAIN OS address {a:#x} is outside the image")),
        }
    };
    let be = |b: &[u8]| u32::from_be_bytes(b.try_into().unwrap()) as u64;
    let h = at(HOOK, 8)?;
    if h[..2] != [0x4e, 0xb9] || h[6..] != [0x4e, 0x71] {
        return Ok(vec![]);
    }
    let loader = be(&h[2..6]);
    let l = at(loader, 6)?;
    if l[..2] != [0x41, 0xf9] {
        return Err(err!(
            "the reset hook calls {loader:#x}, which is not a patchkit loader"
        ));
    }
    let mut p = be(&l[2..6]);
    let mut out = vec![];
    loop {
        let len = be(at(p, 4)?);
        p += 4;
        if len == u64::from(END_MARK) {
            break;
        }
        if len == u64::from(FILL_MARK) {
            p += 12; // a fill record builds rows from a segment's own bytes: it adds no segment
            continue;
        }
        let dest = be(at(p, 4)?);
        let bss = be(at(p + 4, 4)?);
        p += 8;
        let payload = at(p, len as usize)?.to_vec();
        p += len;
        out.push((dest, payload, bss));
    }
    if p != base + main.len() as u64 {
        return Err(err!(
            "the segment chain ends at {p:#x}, not at the image end {:#x}",
            base + main.len() as u64
        ));
    }
    Ok(out)
}
