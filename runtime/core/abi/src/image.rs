//! The `.dkm` image parse: the header, bounds and relocation checks of the loader, on the staged bytes only. Nothing is written.
//! The loader calls `head` first, then its import check, then `sections`. Each returns the error code the loader returns.

use crate::mem::{cstr_len, rd32};
use crate::sha256::Sha;

use dkrt_sdk::*;

const MAGIC: u32 = dkheader::MAGIC;
const HEADER: u32 = dkheader::HEADER;
const NONE: u32 = dkheader::NONE;

/// The header fields the loader uses after the checks (all validated by `head`).
#[derive(Clone, Copy, Debug)]
pub struct Head {
    /// The runtime version the module needs (header word, with the trace flag bit).
    pub needs: u32,
    pub image_off: u32,
    pub image_size: u32,
    pub bss: u32,
    pub reloc_off: u32,
    pub reloc_n: u32,
    pub import_off: u32,
    pub import_n: u32,
    pub init: u32,
    pub fini: u32,
    pub menu: u32,
    pub tick: u32,
}

pub unsafe fn in_file(off: u32, len: u32, size: u32) -> bool {
    off <= size && len <= size - off
}

/// Magic, format, sizes, sha256, runtime version, name, then the field and bounds checks, in that order. `f` points at `size` staged bytes; `arena_bytes` is the size of the arena the module would load into.
pub unsafe fn head(f: *const u8, size: u32, arena_bytes: u32) -> Result<Head, i32> {
    if size < HEADER
        || rd32(f) != MAGIC
        || rd32(f.add(dkheader::H_FORMAT as usize)) != dkheader::FORMAT
    {
        return Err(E_FORMAT);
    }
    let hdr = rd32(f.add(dkheader::H_HDRSIZE as usize));
    if rd32(f.add(dkheader::H_SIZE as usize)) != size || hdr != HEADER {
        return Err(E_FORMAT);
    }
    // the file's own sha256, over the file with the sha field read as zeros
    let h_sha = dkheader::H_SHA as usize;
    let mut want = [0u8; 32];
    let mut i = 0;
    while i < 32 {
        want[i] = *f.add(h_sha + i);
        i += 1;
    }
    let mut sha = Sha::new();
    sha.update(f, h_sha as u32);
    sha.update_zeros(32);
    sha.update(f.add(h_sha + 32), size - (h_sha as u32 + 32));
    let mut got = [0u8; 32];
    sha.finish(got.as_mut_ptr());
    if got != want {
        return Err(E_SHA);
    }
    // the runtime version the module needs: another major or minor than the runtime's, or a higher patch, refuses (0.x: a minor breaks)
    let needs = rd32(f.add(dkheader::H_RUNTIME as usize));
    if !crate::runtime_state::runtime_accepts(needs) {
        return Err(E_CONTRACT);
    }
    let name = f.add(dkheader::H_NAME as usize);
    let nlen = cstr_len(name, dkheader::NAME_LEN as usize);
    // a name with no NUL fills the field, which the rule refuses
    if !dkheader::valid_module_name(core::slice::from_raw_parts(name, nlen)) {
        return Err(E_FORMAT);
    }
    let image_off = rd32(f.add(dkheader::H_IMAGE_OFF as usize));
    let image_size = rd32(f.add(dkheader::H_IMAGE_SIZE as usize));
    let bss = rd32(f.add(dkheader::H_BSS as usize));
    let align = rd32(f.add(dkheader::H_ALIGN as usize));
    let reloc_off = rd32(f.add(dkheader::H_RELOC_OFF as usize));
    let reloc_n = rd32(f.add(dkheader::H_RELOC_N as usize));
    let import_off = rd32(f.add(dkheader::H_IMPORT_OFF as usize));
    let import_n = rd32(f.add(dkheader::H_IMPORT_N as usize));
    let init = rd32(f.add(dkheader::H_INIT as usize));
    let fini = rd32(f.add(dkheader::H_FINI as usize));
    let menu = rd32(f.add(dkheader::H_MENU as usize));
    let tick = rd32(f.add(dkheader::H_TICK as usize));
    if align == 0
        || align > 16
        || align & (align - 1) != 0
        || image_size == 0
        || image_size > size
        || bss > arena_bytes
    {
        return Err(E_FORMAT);
    }
    if !in_file(image_off, image_size, size)
        || image_off & 15 != 0
        || reloc_n > dkheader::MAX_RELOCS
        || import_n > dkheader::MAX_CF_IMPORTS
        || !in_file(reloc_off, reloc_n * dkheader::CF_RELOC_LEN, size)
        || !in_file(import_off, import_n * dkheader::CF_IMPORT_LEN, size)
    {
        return Err(E_FORMAT);
    }
    if (init != NONE && init >= image_size)
        || (fini != NONE && fini >= image_size)
        || (menu != NONE && menu >= image_size)
        || (tick != NONE && tick >= image_size)
    {
        return Err(E_FORMAT);
    }
    Ok(Head {
        needs,
        image_off,
        image_size,
        bss,
        reloc_off,
        reloc_n,
        import_off,
        import_n,
        init,
        fini,
        menu,
        tick,
    })
}

/// The relocation table: kind, bounds, import index. Runs after the loader's import check.
pub unsafe fn sections(f: *const u8, head: &Head) -> Result<(), i32> {
    let mut i = 0;
    while i < head.reloc_n as usize {
        let e = f.add(head.reloc_off as usize + i * dkheader::CF_RELOC_LEN as usize);
        let off = rd32(e.add(dkheader::CF_RELOC_OFFSET as usize));
        let kind = rd32(e.add(dkheader::CF_RELOC_KIND as usize));
        let k = kind >> 24;
        if off > head.image_size - 4
            || (k != 0 && k != 1)
            || (k == 1 && (kind & 0xff_ffff) >= head.import_n)
        {
            return Err(E_FORMAT);
        }
        i += 1;
    }
    Ok(())
}

/// Which relocations `relocate` applies: the image-relative ones (kind 0, `base`), the import ones (kind 1, the address of the import), or both.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pass {
    Base,
    Imports,
    Both,
}

/// The kind-0 relocations of a staged file: which words of its unplaced image get the load base added. For a reader that judges an image before it is placed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BaseRelocations {
    entries: *const u8,
    n: u32,
}

impl BaseRelocations {
    /// No relocations: what a placed image has left.
    pub const NONE: BaseRelocations = BaseRelocations {
        entries: core::ptr::null(),
        n: 0,
    };

    /// The table of the staged file `f`.
    ///
    /// # Safety
    /// `head` and `sections` accepted the file, which stays readable for as long as the value, or a copy of it, is used.
    pub unsafe fn of(f: *const u8, head: &Head) -> BaseRelocations {
        BaseRelocations {
            entries: f.add(head.reloc_off as usize),
            n: head.reloc_n,
        }
    }

    /// Does `relocate` add the base to the word at image offset `off`, and how many times.
    pub fn bases_at(&self, off: u32) -> u32 {
        let mut bases = 0;
        for i in 0..self.n as usize {
            // SAFETY: `of` was given a table of `n` entries that is readable.
            let (at, kind) = unsafe {
                let e = self.entries.add(i * dkheader::CF_RELOC_LEN as usize);
                (
                    rd32(e.add(dkheader::CF_RELOC_OFFSET as usize)),
                    rd32(e.add(dkheader::CF_RELOC_KIND as usize)) >> 24,
                )
            };
            if at == off && kind == 0 {
                bases += 1;
            }
        }
        bases
    }
}

/// Copy the image of the staged file to `mem` and zero its bss. `head` is validated.
pub unsafe fn copy(mem: *mut u8, f: *const u8, head: &Head) {
    let mut i = 0;
    while i < head.image_size as usize {
        *mem.add(i) = *f.add(head.image_off as usize + i);
        i += 1;
    }
    i = 0;
    while i < head.bss as usize {
        *mem.add(head.image_size as usize + i) = 0;
        i += 1;
    }
}

/// Apply the relocations of `pass` to the copied image at `mem`, which is placed at `base`: a kind-0 word gets `base` added, a kind-1 word the address `imports[n]` of
/// its import. `sections` validated the table. A word has one kind, so the two passes in either order give what `Both` gives.
pub unsafe fn relocate(
    mem: *mut u8,
    f: *const u8,
    head: &Head,
    base: u32,
    imports: &[u32],
    pass: Pass,
) {
    let mut i = 0;
    while i < head.reloc_n as usize {
        let e = f.add(head.reloc_off as usize + i * dkheader::CF_RELOC_LEN as usize);
        let off = rd32(e.add(dkheader::CF_RELOC_OFFSET as usize)) as usize;
        let kind = rd32(e.add(dkheader::CF_RELOC_KIND as usize));
        i += 1;
        let add = if kind >> 24 == 0 {
            if pass == Pass::Imports {
                continue;
            }
            base
        } else {
            if pass == Pass::Base {
                continue;
            }
            imports[(kind & 0xff_ffff) as usize]
        };
        let p = mem.add(off);
        crate::mem::wr32(p, rd32(p).wrapping_add(add));
    }
}

#[cfg(test)]
mod tests;
