//! One entry of the relay pool (docs/plans/site-relay.md sections 3.4 and 3.5): its memory layout and its writes.
//!
//! A relay site is patched once with `jmp.l` to the thunk of its entry and keeps that patch for the rest of the session. An entry is `BYTES` (128) long and 16-aligned (the pool is, so a
//! cache-line flush covers an entry exactly):
//!
//! ```text
//!  +0   4FEF FFFC       lea    -4(%sp),%sp
//!  +4   48D7 0100       movem.l %a0,(%sp)               pushes the site's a0
//!  +8   41F9 <desc>     lea    desc,%a0                desc = entry + 32
//!  +14  4EF9 <shared>   jmp    relay_shared            (runtime/core/src/cf/relay.s)
//!  +20  4E71 x 6        nop padding up to +32
//!  +32  row u32         the callback of the site's owner, 0: no owner (the stub continues)
//!  +36  arg u32         0 for now
//!  +40  tail u32        entry + 48: the tail the entry owns
//!  +44  resume u32      where a `Consumed` action continues: entry + 48 + the resume offset of the tail (the start of the tail for a site that does not consume)
//!  +48  tail bytes      the tail built from the port file's recipe and the live site (at most 80, `dkheader::TAIL_MAX`); the rest is padding
//! ```
//!
//! The thunk uses LEA and MOVEM, which leave the condition codes alone: a `move.l %a0,-(%sp)` would set N and Z and clear V and C before `relay_shared` saves them. The descriptor offsets
//! are the `DESC_*` of `relay.s`, which a test compares with these.
//!
//! The entry owns the tail: the patch of the site outlives the port file, and a tail built from the patched site would hold our own `jmp`. The tail is built from the recipe and the
//! live stock bytes before the site is patched and never again ([`TailBuild`]; the port file holds no firmware bytes). The thunk, `arg` and tail are written once ([`RelayEntry::write`]); an owner's start and stop write `row` only.

use crate::package::loader::cf_code::{JMP_L, NOP};
use crate::package::loader::port::SITE_LEN_MAX;
use crate::package::loader::tail_build::TailBuild;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_sdk::E_RANGE;

const _: () = assert!(RelayEntry::TAIL as usize + dkheader::TAIL_MAX == RelayEntry::BYTES as usize);

/// `lea -4(%sp),%sp`, `movem.l %a0,(%sp)` (register mask 0x0100), `lea <abs32>,%a0`, `jmp <abs32>`, `nop`: none of them changes the condition codes.
const LEA_SP_M4: [u8; 4] = [0x4f, 0xef, 0xff, 0xfc];
const MOVEM_A0_SP: [u8; 4] = [0x48, 0xd7, 0x01, 0x00];
const LEA_A0_ABS: u16 = 0x41f9;

/// The entry at one address of the pool. A value, not a record: what is in use is the pool's claims.
#[derive(Clone, Copy)]
pub(super) struct RelayEntry {
    at: u32,
}

impl RelayEntry {
    /// Bytes of an entry (`[limits.format] relay_entry_bytes`).
    pub(super) const BYTES: u32 = dkheader::RELAY_ENTRY_BYTES;
    /// The thunk takes the bytes up to the descriptor; the offset of the descriptor.
    pub(super) const DESC: u32 = 32;
    /// The words of the descriptor, as offsets from it (`DESC_ROW`, `DESC_ARG` and `DESC_TAIL` of `relay.s`).
    pub(super) const DESC_ROW: u32 = 0;
    pub(super) const DESC_ARG: u32 = 4;
    pub(super) const DESC_TAIL: u32 = 8;
    pub(super) const DESC_RESUME: u32 = 12;
    /// The offset of the tail bytes in an entry; the entry holds `dkheader::TAIL_MAX` of them.
    pub(super) const TAIL: u32 = 48;

    /// The entry at `addr`, 16-aligned.
    pub(super) fn at(addr: u32) -> RelayEntry {
        debug_assert!(addr & 15 == 0);
        RelayEntry { at: addr }
    }

    /// The address of the thunk: what the patched site jumps to.
    pub(super) fn thunk(&self) -> u32 {
        self.at
    }

    fn desc(&self) -> u32 {
        self.at + Self::DESC
    }

    /// Write the thunk, the descriptor (row 0: no owner yet) and the tail of the entry, and flush its lines. The tail is built by `tail` from the `len` live bytes of the site at `site`
    /// (the caller checked them against the port file's check value) and ends in the jump back behind them; the stub at `shared` runs behind the thunk. Before the site is patched,
    /// once per entry. `E_FORMAT` when the recipe reads past the site, `E_RANGE` when the tail does not fit the entry, with nothing written.
    pub(super) unsafe fn write<P: PackagePlatform>(
        &self,
        p: &P,
        shared: u32,
        tail: TailBuild,
        site: u32,
        len: u32,
    ) -> Result<(), i32> {
        let mut b = [0u8; Self::BYTES as usize];
        let mut stock = [0u8; SITE_LEN_MAX as usize];
        let len = (len as usize).min(stock.len());
        p.read_code(site, &mut stock[..len]);
        tail.build(
            &stock[..len],
            site.wrapping_add(len as u32),
            &mut b[Self::TAIL as usize..],
        )?;
        b[0..4].copy_from_slice(&LEA_SP_M4);
        b[4..8].copy_from_slice(&MOVEM_A0_SP);
        b[8..10].copy_from_slice(&LEA_A0_ABS.to_be_bytes());
        b[10..14].copy_from_slice(&self.desc().to_be_bytes());
        b[14..16].copy_from_slice(&JMP_L.to_be_bytes());
        b[16..20].copy_from_slice(&shared.to_be_bytes());
        for pad in b[20..Self::DESC as usize].chunks_exact_mut(2) {
            pad.copy_from_slice(&NOP.to_be_bytes());
        }
        let tail_word = (Self::DESC + Self::DESC_TAIL) as usize;
        b[tail_word..tail_word + 4].copy_from_slice(&(self.at + Self::TAIL).to_be_bytes());
        let resume_word = (Self::DESC + Self::DESC_RESUME) as usize;
        b[resume_word..resume_word + 4]
            .copy_from_slice(&(self.at + Self::TAIL + tail.resume()).to_be_bytes());
        p.write_code(self.at, &b);
        p.flush(self.at, Self::BYTES);
        Ok(())
    }

    /// Set the row: the callback of the site's owner. The caller holds the interrupt mask.
    pub(super) unsafe fn fill_row<P: PackagePlatform>(&self, p: &P, row: u32) {
        let at = self.desc() + Self::DESC_ROW;
        p.write_word(at, row);
        p.flush(at & !15, 16);
    }

    /// Set the row to 0: no owner, the stub continues through the tail. The caller holds the interrupt mask.
    pub(super) unsafe fn clear_row<P: PackagePlatform>(&self, p: &P) {
        self.fill_row(p, 0);
    }
}

#[cfg(test)]
mod tests;
