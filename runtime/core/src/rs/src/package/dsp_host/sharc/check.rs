//! Checking a DSP section against this runtime and image.

use super::{have_link, info, init_once, iw, SharcHost};
use crate::package::handlers::services;
use core::ptr::read_volatile;
use dkrt_abi::dsp::*;
use dkrt_abi::mem::cstr_eq;
use dkrt_abi::mem::cstr_len;
use dkrt_abi::mem::rd32;
use dkrt_sdk::*;

/// Bytes of the range a module needs, before the granule: image, bss, then the state blocks the services counted (`Job::state_bytes`: the voices' and the effects' states,
/// each block rounded to 8). The services checked the counts, so nothing overflows.
pub(crate) fn extent(image_size: u32, bss: u32, state_bytes: u32) -> u32 {
    ((image_size + bss + 7) & !7) + state_bytes
}

/// An exported DSP symbol of `dyndsp_info`; 0 when there is none of that name.
pub(crate) unsafe fn dsp_symbol(name: *const u8) -> u32 {
    let n = iw(I_NIMPORT);
    let mut i = 0;
    while i < n {
        let e = (info().add(I_IMPORTS) as *const u8).add(DSP_IMPORT_LEN as usize * i as usize);
        if cstr_eq(e, name) {
            return read_volatile(e.add(DSP_IMPORT_ADDR as usize) as *const u32);
        }
        i += 1;
    }
    0
}

impl SharcHost {
    /// Validate the DSP section `[off, off + size)` of the staged file `f` for this runtime and image. Writes only `job`.
    pub(crate) unsafe fn check(
        &self,
        f: *const u8,
        off: u32,
        size: u32,
        file_size: u32,
        job: &mut Job,
    ) -> i32 {
        init_once();
        if !in_sec(off, size, file_size) || size < DSP_HEADER {
            return E_DSP_FORMAT;
        }
        let s = f.add(off as usize);
        let version = rd32(s.add(DSP_H_VERSION as usize));
        if rd32(s.add(DSP_H_MAGIC as usize)) != DSP_MAGIC
            || (version != DSP_V1
                && version != DSP_V2
                && version != DSP_V3
                && version != DSP_V4
                && version != DSP_V5)
        {
            return E_DSP_FORMAT;
        }
        if !have_link() {
            return E_NO_DSP;
        }
        if rd32(s.add(DSP_H_DEVICE as usize)) != iw(I_DEVICE) {
            return E_DSP_DEVICE;
        }
        let image_size = rd32(s.add(DSP_H_IMAGE_SIZE as usize));
        let bss = rd32(s.add(DSP_H_BSS as usize));
        let align = rd32(s.add(DSP_H_ALIGN as usize));
        let (image_off, reloc_off, nreloc) = (
            rd32(s.add(DSP_H_IMAGE_OFF as usize)),
            rd32(s.add(DSP_H_RELOC_OFF as usize)),
            rd32(s.add(DSP_H_RELOC_N as usize)),
        );
        let (import_off, nimport) = (
            rd32(s.add(DSP_H_IMPORT_OFF as usize)),
            rd32(s.add(DSP_H_IMPORT_N as usize)),
        );
        let (voice_off, nvoice) = (
            rd32(s.add(DSP_H_VOICE_OFF as usize)),
            rd32(s.add(DSP_H_VOICE_N as usize)),
        );
        // version 4: the effect records
        let (fx_off, nfx) = if version >= DSP_V4 {
            (
                rd32(s.add(DSP_H_FX_OFF as usize)),
                rd32(s.add(DSP_H_FX_N as usize)),
            )
        } else {
            (0, 0)
        };
        let vstride = match version {
            DSP_V1 => VOICE_V1,
            DSP_V2 => VOICE_V2,
            _ => VOICE_V3,
        };
        if image_size > iw(I_AREA_BYTES)
            || bss > iw(I_AREA_BYTES)
            || image_size == 0
            || image_size & 3 != 0
            || bss & 3 != 0
            || !(8..=GRANULE).contains(&align)
            || align & (align - 1) != 0
            || nreloc > MAX_RELOCS
            || nimport > MAX_IMPORTS
            || !in_sec(image_off, image_size, size)
            || !in_sec(reloc_off, nreloc * RELOC_LEN, size)
            || !in_sec(import_off, nimport * DSP_IMPORT_LEN, size)
        {
            return E_DSP_FORMAT;
        }
        let bank_off = if version == DSP_V5 {
            rd32(s.add(DSP_H_BANK_OFF as usize))
        } else {
            0
        };
        let sec = DspSec {
            s,
            version,
            size,
            image_size,
            image_off,
            reloc_off,
            nreloc,
            import_off,
            nimport,
            voice_off,
            nvoice,
            fx_off,
            nfx,
            vstride,
            bank_off,
        };
        // the entries of the tables the services own: track table, voices, effects
        job.state_bytes = 0;
        job.accepted = 0;
        let r = services().dsp_check_sections(&sec, job);
        if r != OK {
            return r;
        }
        // an entry that no loaded service owns would load as nothing: refuse it as a missing service (the boot plan already refuses a module that needs a service nobody
        // provides, `E_MISSING`; this is the backstop for a section whose header table does not say so)
        if job.accepted != nvoice.saturating_add(nfx) {
            return E_MISSING;
        }
        // the range must fit the area at all (a later load may still find it taken: reserve())
        let need = extent(image_size, bss, job.state_bytes);
        if need > iw(I_AREA_BYTES) || (need + GRANULE - 1) & !(GRANULE - 1) > iw(I_AREA_BYTES) {
            return E_DSP_NOSPACE;
        }
        let mut i = 0;
        while i < nimport {
            let p = s.add(import_off as usize + DSP_IMPORT_LEN as usize * i as usize);
            if cstr_len(p, DSP_IMPORT_LEN as usize) == DSP_IMPORT_LEN as usize {
                return E_DSP_FORMAT;
            }
            let v = dsp_symbol(p);
            if v == 0 {
                return E_DSP_IMPORT;
            }
            job.import_vals[i as usize] = v;
            i += 1;
        }
        i = 0;
        while i < nreloc {
            let e = s.add(reloc_off as usize + RELOC_LEN as usize * i as usize);
            let o = rd32(e.add(RELOC_OFFSET as usize));
            let w = rd32(e.add(RELOC_WORD as usize));
            let (kind, class, imp) = (w >> 28, (w >> 24) & 15, w & 0xffff);
            if o > image_size - 6
                || kind > 1
                || class > 2
                || (class == 2 && imp >= nimport)
                || (kind == 0 && class == 1)
            {
                return E_DSP_FORMAT;
            }
            i += 1;
        }
        // voice and effect rows, then the voices' types
        let r = services().dsp_check_rows(&sec);
        if r != OK {
            return r;
        }
        let r = services().dsp_check_types(&sec);
        if r != OK {
            return r;
        }
        job.image = s.add(image_off as usize);
        job.image_size = image_size;
        job.bss = bss;
        job.align = align;
        job.relocs = s.add(reloc_off as usize);
        job.nreloc = nreloc;
        job.imports = s.add(import_off as usize);
        job.nimport = nimport;
        job.voices = s.add(voice_off as usize);
        job.nvoice = nvoice;
        job.vstride = vstride;
        job.fxs = s.add(fx_off as usize);
        job.nfx = nfx;
        job.bank = if version == 5 {
            s.add(bank_off as usize)
        } else {
            core::ptr::null()
        };
        OK
    }
}
