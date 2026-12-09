//! Placing a module's DSP part: a range in the area, the relocated image in an arena block, the rows claimed; and giving it back.

use super::{ds, extent, retained, SharcHost};
use crate::package::handlers::{services, Claim};
use crate::package::resident::arena;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::dsp::*;
use dkrt_abi::link::Owner;
use dkrt_abi::mem::rd32;
use dkrt_sdk::*;

unsafe fn le16(p: *const u8) -> u32 {
    (*p as u32) | ((*p.add(1) as u32) << 8)
}

unsafe fn put_le16(p: *mut u8, v: u32) {
    *p = v as u8;
    *p.add(1) = (v >> 8) as u8;
}

impl SharcHost {
    /// Reserve everything a module's DSP part needs: a range in the area, an arena block with the relocated image, the voice rows.
    /// Nothing is sent yet. On an error nothing is left reserved.
    pub(crate) unsafe fn place(&self, rec: usize, job: &Job) -> i32 {
        if retained() {
            return E_BUSY;
        }
        // a service may need a slot of its own: refuse before anything is reserved
        let r = services().dsp_admit(job);
        if r != OK {
            return r;
        }
        let d = ds();
        let len = (extent(job.image_size, job.bss, job.state_bytes) + GRANULE - 1) & !(GRANULE - 1);
        let off = match self.area().first_fit(len, job.align) {
            Some(o) => o,
            None => return E_DSP_NOSPACE,
        };
        let block = arena::alloc(job.image_size);
        if block.is_null() {
            return E_NOMEM;
        }
        let buf: *mut u8 = block.ptr();
        let base = self.area().base() + off;
        // copy, then relocate: abs24 / abs32 fields of 48-bit instructions, shifted by where the object sits in L2
        let mut i = 0;
        while i < job.image_size as usize {
            *buf.add(i) = *job.image.add(i);
            i += 1;
        }
        let pc_shift = (base - L2_BYTE_BASE) / 2;
        let byte_shift = base - L2_BYTE_BASE;
        i = 0;
        while i < job.nreloc as usize {
            let e = job.relocs.add(RELOC_LEN as usize * i);
            let o = rd32(e.add(RELOC_OFFSET as usize)) as usize;
            let w = rd32(e.add(RELOC_WORD as usize));
            let (kind, class, imp) = (w >> 28, (w >> 24) & 15, (w & 0xffff) as usize);
            let add = match class {
                0 => pc_shift,
                1 => byte_shift,
                _ => job.import_vals[imp],
            };
            let p = buf.add(o);
            if kind == 0 {
                let v = (((*p.add(2)) as u32) << 16 | le16(p.add(4))).wrapping_add(add);
                if v >= 1 << 24 {
                    arena::free(block);
                    return E_DSP_FORMAT;
                }
                *p.add(2) = (v >> 16) as u8;
                put_le16(p.add(4), v & 0xffff);
            } else {
                let v = (le16(p.add(2)) << 16 | le16(p.add(4))).wrapping_add(add);
                put_le16(p.add(2), v >> 16);
                put_le16(p.add(4), v & 0xffff);
            }
            i += 1;
        }
        // the services claim their rows: the voice states follow image and bss (8-aligned), then the effect states, in record order
        let mut claim = Claim {
            rec,
            job,
            base,
            byte_shift,
            state_at: (job.image_size + job.bss + 7) & !7,
        };
        services().dsp_claim(&mut claim);
        self.area().set(rec, off, len);
        d.send_base = base;
        d.send_len = job.image_size;
        d.send_buf = block;
        OK
    }

    /// Give back what `reserve` took for module record `rec` (the rows must have been cleared first).
    unsafe fn unreserve(&self, rec: usize) {
        services().dsp_release(rec);
        self.area().clear(rec);
    }

    /// The pc that a DSP entry has when the range of record `rec` is placed: `entry` is the byte offset of a text symbol in the file's DSP image (linked at the nominal base).
    pub(crate) unsafe fn placed_pc(&self, rec: usize, entry: u32) -> u32 {
        L2_SW_BASE + (self.area().range_base(rec) - L2_BYTE_BASE) / 2 + entry / 2
    }

    /// Undo a `reserve` that was never started (the CF side failed after it).
    pub(crate) unsafe fn cancel(&self, rec: usize) {
        if retained() {
            return;
        }
        let d = ds();
        if !d.send_buf.is_null() {
            arena::free(d.send_buf);
            d.send_buf = DevAddr::NULL;
        }
        self.unreserve(rec);
    }

    /// Invalidate published DSP rows; does not release code/state or transfer sources.
    pub(crate) unsafe fn quiesce(&self, rec: usize) -> bool {
        if retained() {
            return false;
        }
        let d = ds();
        if !self.area().holds(rec) {
            return true;
        }
        // the load of this module may have a transfer on the wire that reads its image buffer: wait for it before anything is freed
        if d.phase != PH_IDLE && d.pending.rec as usize == rec {
            if !crate::package::link::lk().drain(Owner::Loader) {
                return false;
            }
            d.ticket = 0;
        }
        services().dsp_clear(rec)
    }

    /// Release only after the caller has confirmed invalidation and CF admission/drain.
    pub(crate) unsafe fn free(&self, rec: usize) {
        if !retained() {
            self.unreserve(rec);
        }
    }

    pub(crate) unsafe fn release(&self, rec: usize) -> bool {
        if !self.quiesce(rec) {
            ds().phase = PH_RETAINED;
            return false;
        }
        self.free(rec);
        true
    }
}
