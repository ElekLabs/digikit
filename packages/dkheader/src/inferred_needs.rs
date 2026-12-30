//! [`Needs`]: what a `.dkm` takes of the device, inferred from the file's own contents (docs/design/digikit-dkm.md, "Needs are inferred").
//!
//! A module does not say what it needs: this crate reads the same fields the loader reads (the header's image and bss sizes, the `register`
//! records, the DSP section's header and voice table) and works out the arena blocks, the DSP range, the voice rows and the registry rows a load
//! takes. A hand-built or contributed file cannot misreport, because there is no declaration to misreport. The runtime enforces the same limits at
//! load; this is the answer before the load (the DIGIKIT menu, the host app, `dk run`, `module:check`).
//!
//! The file is read through [`Bytes`], so the device can feed it from store sector reads (it never stages the file) and a host from a slice.
//! Every field is checked the way the loader checks it (bounds, counts); a file the loader would refuse gives an [`Error`], never a panic.
//! The code avoids `match` on dense integer values (a jump table is not ColdFire code), multiplications that can overflow and anything that
//! allocates: it runs in the DIGIKIT menu.
//!
//! What is not checked: the file's sha256 (the loader does), the device and the runtime version, names, imports, relocations and the contents of
//! the records. The only input the answer needs from outside is the device's limits, which [`Needs`] is compared with elsewhere (`dkrt_fit`).

use crate::{table, uses::USE_BYTES, Bytes, Claim, Error, *};

/// Most claims on pools that a file lists (its `USES` items and the voice and effect rows of its DSP section): a file with more is refused as unreadable, never judged in part.
pub const NEED_CLAIMS: usize = 8;

/// What a load takes: the memory it needs (`MemoryFit`: the file against the staging buffer, the arena blocks, the DSP range and its alignment) and its claims on the counted
/// pools of the resource ledger (the `USES` of the header table, and the DSP section's voice and effect rows), each as (owner hash, pool name hash, units).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    /// The file's size: it must fit the staging buffer.
    pub file_size: u32,
    /// The arena blocks the module keeps: image and bss (the payload rounded to 16, plus the block header), and the record block its `init` committed (the keys table's `record_bytes`). A module's block holds its record at the tail (`record_block_bytes`).
    pub arena: u32,
    /// The arena block of the relocated DSP image, held while it is sent (0: no DSP section).
    pub arena_xfer: u32,
    /// DSP area bytes: image, bss and voice states, rounded to the granule (0: no DSP section).
    pub dsp_area: u32,
    pub dsp_align: u32,
    claims: [Claim; NEED_CLAIMS],
    n_claims: u8,
}

impl Needs {
    /// DSP area bytes with the room a placement can lose to alignment (up to `dsp_align - 8` bytes).
    pub fn dsp_need(&self) -> u32 {
        if self.dsp_area == 0 {
            0
        } else {
            self.dsp_area
                .saturating_add(self.dsp_align.max(DSP_SLACK) - DSP_SLACK)
        }
    }

    /// What a load takes of the arena: the module's blocks and the block of its DSP image, which are in the arena together until the transfer ends.
    pub fn arena_total(&self) -> u32 {
        self.arena.saturating_add(self.arena_xfer)
    }

    /// The claims on pools, in the order the file lists them.
    pub fn claims(&self) -> &[Claim] {
        &self.claims[..self.n_claims as usize]
    }

    /// Adds a claim of `count` units on the pool unless the file lists one already (its header says it): the voice and effect rows of a DSP section are counted from the section
    /// for a file whose table does not.
    fn claim_if_absent(&mut self, owner: u32, resource: u32, count: u32) -> Result<(), Error> {
        if self
            .claims()
            .iter()
            .any(|c| c.owner == owner && c.resource == resource)
        {
            return Ok(());
        }
        self.claim(owner, resource, count)
    }

    /// Adds a claim of `count` units on the pool (`owner`, `resource`); a second claim on one pool adds to the first. `Err` when the file lists more pools than `NEED_CLAIMS`.
    pub fn claim(&mut self, owner: u32, resource: u32, count: u32) -> Result<(), Error> {
        if count == 0 {
            return Ok(());
        }
        let n = self.n_claims as usize;
        for c in &mut self.claims[..n] {
            if c.owner == owner && c.resource == resource {
                c.count = c.count.saturating_add(count);
                return Ok(());
            }
        }
        if n == NEED_CLAIMS {
            return Err(Error::Sizes);
        }
        self.claims[n] = Claim {
            owner,
            resource,
            count,
        };
        self.n_claims += 1;
        Ok(())
    }
}

/// The arena bytes a block of `n` payload bytes takes: `n` rounded to 16 and the header.
pub fn arena_block(n: u32) -> Option<u32> {
    (n.checked_add(15)? & !15).checked_add(ARENA_HDR)
}

fn word<B: Bytes>(src: &mut B, at: u32) -> Result<u32, Error> {
    let mut b = [0u8; 4];
    if !src.read(at, &mut b) {
        return Err(Error::Unreadable);
    }
    Ok(u32::from_be_bytes(b))
}

/// Does the file's ColdFire import table list the register call of Workbench settings (`imports_ui`)?
fn registers_ui<B: Bytes>(src: &mut B, off: u32, n: u32) -> Result<bool, Error> {
    let mut i = 0;
    while i < n {
        let mut name = [0u8; CF_IMPORT_LEN as usize];
        if !src.read(off + i * CF_IMPORT_LEN, &mut name) {
            return Err(Error::Unreadable);
        }
        let len = name.iter().position(|&b| b == 0).unwrap_or(name.len());
        if imports_ui(&name[..len]) {
            return Ok(true);
        }
        i += 1;
    }
    Ok(false)
}

/// `off + len` lies in `size` (the loader's `in_file`), without overflow.
fn inside(off: u32, len: u32, size: u32) -> bool {
    off <= size && len <= size - off
}

/// The needs of the file `src` reads: see the module's text. `Err` for a file the loader would refuse for its format, or one that cannot be read.
pub fn needs_of<B: Bytes>(src: &mut B) -> Result<Needs, Error> {
    read_file(src).map(|(needs, _, _)| needs)
}

/// What the DIGIKIT menu lists of a `.dkm`, read in the one pass of [`needs_of`]: the needs, the version of the module (the header word `H_VERSION`) and its identity (the
/// file's `IDENTITY` entry, or [`Identity::inferred`] for a file packed without one).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Listing {
    pub needs: Needs,
    pub identity: Identity,
    /// The name a person reads (the `NAME` entry), empty for a file packed without one.
    pub name: DisplayName,
    /// major << 16 | minor << 8 | patch
    pub version: u32,
    /// The hard `NEEDS` items of the file's header table (the services and platform capabilities it cannot load without), for the planner's resolver to judge.
    pub hard_needs: HardNeeds,
}

/// The hard `NEEDS` items a file lists, kept as the menu reads them: at most [`PROVIDER_MAX`] services (the most a package may need: the lifecycle's `MAX_NEEDS`) and as many
/// platform capabilities. A file with more is refused as malformed, never judged in part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HardNeeds {
    services: [Need; PROVIDER_MAX as usize],
    n_services: u8,
    platform: [Need; PROVIDER_MAX as usize],
    n_platform: u8,
}

impl HardNeeds {
    /// The hard items of `services` and `platform` (a soft one is dropped, as the file reader does); `None` when more are hard than a package may have.
    pub fn of(services: &[Need], platform: &[Need]) -> Option<HardNeeds> {
        let mut h = HardNeeds::default();
        for n in services {
            h.add(*n, false).ok()?;
        }
        for n in platform {
            h.add(*n, true).ok()?;
        }
        Some(h)
    }

    /// The hard service needs, in the order the file lists them.
    pub fn services(&self) -> &[Need] {
        &self.services[..self.n_services as usize]
    }

    /// The hard platform capability needs, in the order the file lists them.
    pub fn platform(&self) -> &[Need] {
        &self.platform[..self.n_platform as usize]
    }

    /// Takes in a `NEEDS` item; a soft one is dropped (it never refuses a load), too many hard ones are `Error::Register`.
    fn add(&mut self, need: Need, platform: bool) -> Result<(), Error> {
        if !need.hard {
            return Ok(());
        }
        let (list, n) = if platform {
            (&mut self.platform, &mut self.n_platform)
        } else {
            (&mut self.services, &mut self.n_services)
        };
        if *n as usize == list.len() {
            return Err(Error::Register);
        }
        list[*n as usize] = need;
        *n += 1;
        Ok(())
    }
}

/// What the header table says of the module itself.
#[derive(Default)]
struct Declared {
    identity: Option<Identity>,
    name: DisplayName,
}

/// The listing of the file `src` reads; `Err` as for [`needs_of`].
pub fn listing_of<B: Bytes>(src: &mut B) -> Result<Listing, Error> {
    let (needs, declared, hard_needs) = read_file(src)?;
    Ok(Listing {
        hard_needs,
        identity: declared
            .identity
            .unwrap_or_else(|| Identity::inferred(&needs)),
        name: declared.name,
        version: word(src, H_VERSION)?,
        needs,
    })
}

/// The needs of the file and what its table says of the module.
fn read_file<B: Bytes>(src: &mut B) -> Result<(Needs, Declared, HardNeeds), Error> {
    let size = src.size();
    if size < HEADER || word(src, H_MAGIC)? != MAGIC || word(src, H_FORMAT)? != FORMAT {
        return Err(Error::Header);
    }
    let hdr = word(src, H_HDRSIZE)?;
    if word(src, H_SIZE)? != size || hdr != HEADER {
        return Err(Error::Header);
    }
    let image = word(src, H_IMAGE_SIZE)?;
    let bss = word(src, H_BSS)?;
    let align = word(src, H_ALIGN)?;
    let (image_off, reloc_off, reloc_n) = (
        word(src, H_IMAGE_OFF)?,
        word(src, H_RELOC_OFF)?,
        word(src, H_RELOC_N)?,
    );
    let (import_off, import_n) = (word(src, H_IMPORT_OFF)?, word(src, H_IMPORT_N)?);
    // the loader's own checks of what it copies (bss against the arena is the one it makes with the device's size: a fit says it)
    if align == 0
        || align > 16
        || align & (align - 1) != 0
        || image == 0
        || image > size
        || image_off & 15 != 0
        || reloc_n > MAX_RELOCS
        || import_n > MAX_CF_IMPORTS
        || !inside(image_off, image, size)
        || !inside(reloc_off, reloc_n * CF_RELOC_LEN, size)
        || !inside(import_off, import_n * CF_IMPORT_LEN, size)
    {
        return Err(Error::Sizes);
    }
    let total = image.checked_add(bss).ok_or(Error::Sizes)?;
    // a module's block also holds its record (and the Workbench settings part when it imports the register call); a service file's does not
    let block = if word(src, H_ROLE)? == 0 {
        record_block_bytes(total, registers_ui(src, import_off, import_n)?)
    } else {
        total
    };
    let mut n = Needs {
        file_size: size,
        arena: arena_block(block).ok_or(Error::Sizes)?,
        ..Needs::default()
    };
    let (reg_off, reg_size) = (word(src, H_REG_OFF)?, word(src, H_REG_SIZE)?);
    if !inside(reg_off, reg_size, size) {
        return Err(Error::Sizes);
    }
    // every file has a header table (a file of the 0.7 format has none, or another one: the loader refuses it)
    let mut hard = HardNeeds::default();
    let declared = keys_table(src, reg_off, reg_size, &mut n, &mut hard)?;
    let (dsp_off, dsp_size) = (word(src, H_DSP_OFF)?, word(src, H_DSP_SIZE)?);
    if !inside(dsp_off, dsp_size, size) {
        return Err(Error::Sizes);
    }
    if dsp_size >= 4 && word(src, dsp_off)? == peer_voice::MAGIC {
        // STOPGAP: the packed voice of the peer voice host passes these checks (peer_voice.rs).
        // the words the check reads lie in the 88 bytes that every ABI has
        let mut header = [0; peer_voice::HEADER_BYTES_ABI_3];
        if dsp_size < header.len() as u32 {
            return Err(Error::PeerVoice);
        }
        if !src.read(dsp_off, &mut header) {
            return Err(Error::Unreadable);
        }
        let voice = peer_voice::Header::parse(&header, dsp_size as usize)?;
        check_peer_keys(src, voice.machine_key(), reg_off, reg_size)?;
    } else if dsp_size != 0 {
        dsp(src, dsp_off, dsp_size, &mut n)?;
    }
    Ok((n, declared, hard))
}

/// A peer voice must be content modules, with a boot-sized table that binds
/// the submitted code to exactly one machine key.
fn check_peer_keys<B: Bytes>(
    src: &mut B,
    machine_key: u32,
    off: u32,
    size: u32,
) -> Result<(), Error> {
    // DKM role 0 is a content module, rather than a service or firmware port.
    if word(src, H_ROLE)? != 0 || size as usize > table::BOOT_TABLE_MAX {
        return Err(Error::PeerVoice);
    }
    let mut table = [0; table::BOOT_TABLE_MAX];
    let bytes = &mut table[..size as usize];
    if !src.read(off, bytes) {
        return Err(Error::Unreadable);
    }
    peer_voice::check_machine_table(machine_key, bytes)
}

/// The header table of the file (`keys.rs`): the resources the packer wrote in its `USES` entry. The table is read entry by entry (the head, then
/// each entry head; only `USES`, `NEEDS`, `IDENTITY` and `NAME` are read in full), so the menu never holds the whole table. The file's `IDENTITY` and `NAME` items, when it has them.
fn keys_table<B: Bytes>(
    src: &mut B,
    off: u32,
    size: u32,
    n: &mut Needs,
    hard: &mut HardNeeds,
) -> Result<Declared, Error> {
    let mut declared = Declared::default();
    let mut head = [0u8; table::HEAD];
    if (size as usize) < head.len() || !size.is_multiple_of(4) || !src.read(off, &mut head) {
        return Err(Error::Register);
    }
    if u32::from_be_bytes([head[0], head[1], head[2], head[3]]) != table::MAGIC
        || u16::from_be_bytes([head[4], head[5]]) != table::VERSION
    {
        return Err(Error::Register);
    }
    let entries = u16::from_be_bytes([head[6], head[7]]) as usize;
    let mut at = table::HEAD as u32;
    let mut last = 0u16;
    let mut i = 0;
    while i < entries {
        let mut e = [0u8; table::ENTRY_HEAD];
        if size - at < e.len() as u32 || !src.read(off + at, &mut e) {
            return Err(Error::Register);
        }
        let tg = u16::from_be_bytes([e[0], e[1]]);
        let count = u16::from_be_bytes([e[2], e[3]]) as u32;
        let len = u32::from_be_bytes([e[4], e[5], e[6], e[7]]);
        if !table::valid_tag(tg, count as usize)
            || tg <= last
            || len % 4 != 0
            || len > size - at - e.len() as u32
        {
            return Err(Error::Register);
        }
        last = tg;
        // the entry holds `count` items of its tag's size, as `PackageHeader::parse` checks it
        if let Some(w) = table::item_bytes(tg) {
            if count.checked_mul(w as u32) != Some(len) {
                return Err(Error::Register);
            }
        }
        if tg == table::tag::USES {
            // 12 bytes an item (owner, pool, count); the pools of `[records.resources]` (`POOL_*`) are the ones the menu sums, each read as it comes
            let mut k = 0;
            while k < count {
                let mut u = [0u8; USE_BYTES];
                if !src.read(off + at + e.len() as u32 + (USE_BYTES as u32) * k, &mut u) {
                    return Err(Error::Register);
                }
                let pool = (
                    u32::from_be_bytes([u[0], u[1], u[2], u[3]]),
                    u32::from_be_bytes([u[4], u[5], u[6], u[7]]),
                );
                let c = u32::from_be_bytes([u[8], u[9], u[10], u[11]]);
                if pool == POOL_RECORD_BYTES {
                    // the record block the module keeps after `init` is one more arena block (the loader's `arena::alloc` of the records)
                    if c != 0 {
                        n.arena = n
                            .arena
                            .checked_add(arena_block(c).ok_or(Error::Sizes)?)
                            .ok_or(Error::Sizes)?;
                    }
                } else {
                    n.claim(pool.0, pool.1, c)?;
                }
                k += 1;
            }
        }
        if tg == table::tag::NEEDS {
            // 12 bytes an item (service hash, minimum version, flags), as `PackageHeader::needs` reads them
            let mut k = 0;
            while k < count {
                let mut w = [0u8; 12];
                if !src.read(off + at + e.len() as u32 + 12 * k, &mut w) {
                    return Err(Error::Register);
                }
                let flags = u32::from_be_bytes([w[8], w[9], w[10], w[11]]);
                if !needs::flags_ok(flags) {
                    return Err(Error::Register);
                }
                hard.add(
                    Need {
                        service: u32::from_be_bytes([w[0], w[1], w[2], w[3]]),
                        min_version: u32::from_be_bytes([w[4], w[5], w[6], w[7]]),
                        hard: flags & NEED_HARD != 0,
                    },
                    flags & NEED_PLATFORM != 0,
                )?;
                k += 1;
            }
        }
        if tg == table::tag::IDENTITY {
            let mut item = [0u8; IDENTITY_BYTES];
            // one item of `IDENTITY_BYTES`: the shape is checked above (`valid_tag`, `item_bytes`), the item here (`Identity::read`)
            if !src.read(off + at + e.len() as u32, &mut item) {
                return Err(Error::Register);
            }
            declared.identity = Some(Identity::read(&item).ok_or(Error::Register)?);
        }
        if tg == table::tag::NAME {
            let mut item = [0u8; DISPLAY_NAME_BYTES];
            if !src.read(off + at + e.len() as u32, &mut item) {
                return Err(Error::Register);
            }
            declared.name = DisplayName::read(&item).ok_or(Error::Register)?;
        }
        at += e.len() as u32 + len;
        i += 1;
    }
    if at != size {
        return Err(Error::Register);
    }
    Ok(declared)
}

/// The DSP section at `off` (`size` bytes): the arena block of its relocated image, the range it takes of the DSP area and its voice rows. The
/// checks are those of `dsp::check` that decide what the section takes; the range is `extent` of `dsp.rs`, then the granule.
fn dsp<B: Bytes>(src: &mut B, off: u32, size: u32, n: &mut Needs) -> Result<(), Error> {
    if size < DSP_HEADER || word(src, off)? != DSP_MAGIC {
        return Err(Error::Dsp);
    }
    let version = word(src, off + DSP_H_VERSION)?;
    let stride = if version == DSP_V1 {
        VOICE_V1
    } else if version == DSP_V2 {
        VOICE_V2
    } else if (DSP_V3..=DSP_V5).contains(&version) {
        VOICE_V3
    } else {
        return Err(Error::Dsp);
    };
    let image = word(src, off + DSP_H_IMAGE_SIZE)?;
    let bss = word(src, off + DSP_H_BSS)?;
    let align = word(src, off + DSP_H_ALIGN)?;
    let (image_off, reloc_off, nreloc) = (
        word(src, off + DSP_H_IMAGE_OFF)?,
        word(src, off + DSP_H_RELOC_OFF)?,
        word(src, off + DSP_H_RELOC_N)?,
    );
    let (import_off, nimport) = (
        word(src, off + DSP_H_IMPORT_OFF)?,
        word(src, off + DSP_H_IMPORT_N)?,
    );
    let (voice_off, nvoice) = (
        word(src, off + DSP_H_VOICE_OFF)?,
        word(src, off + DSP_H_VOICE_N)?,
    );
    let (fx_off, nfx) = if version >= 4 {
        (word(src, off + DSP_H_FX_OFF)?, word(src, off + DSP_H_FX_N)?)
    } else {
        (0, 0)
    };
    if image == 0
        || image & 3 != 0
        || bss & 3 != 0
        || !(8..=GRANULE).contains(&align)
        || align & (align - 1) != 0
        || nreloc > MAX_RELOCS
        || nimport > MAX_IMPORTS
        || nvoice > MAX_VOICE_ROWS
        || nfx > MAX_FX
        || !inside(image_off, image, size)
        || !inside(reloc_off, nreloc * RELOC_LEN, size)
        || !inside(import_off, nimport * DSP_IMPORT_LEN, size)
        || !inside(voice_off, nvoice * stride, size)
        || !inside(fx_off, nfx * FX_LEN, size)
    {
        return Err(Error::Dsp);
    }
    if version == 5 {
        let record_off = word(src, off + DSP_H_BANK_OFF)?;
        if record_off < DSP_HEADER || record_off & 3 != 0 || !inside(record_off, 32, image_off) {
            return Err(Error::Dsp);
        }
        for (table, len) in [
            (reloc_off, nreloc * RELOC_LEN),
            (import_off, nimport * DSP_IMPORT_LEN),
            (voice_off, nvoice * stride),
            (fx_off, nfx * FX_LEN),
        ] {
            if len != 0 && table < record_off + 32 && record_off < table + len {
                return Err(Error::Dsp);
            }
        }
        let at = off + record_off;
        // The record has little-endian words. Kind 2 is the per-track sample table (two zero blocks of the initialized image, no
        // relocations in them), the only kind.
        if word(src, at)?.swap_bytes() != 2 {
            return Err(Error::Dsp);
        }
        let records = word(src, at + 8)?.swap_bytes();
        let control = word(src, at + 12)?.swap_bytes();
        for i in 4..8 {
            if word(src, at + i * 4)? != 0 {
                return Err(Error::Dsp);
            }
        }
        let blocks = [(records, 512u32), (control, 256u32)];
        for (b, len) in blocks {
            if b & 3 != 0 || !inside(b, len, image) {
                return Err(Error::Dsp);
            }
            for i in 0..len / 4 {
                if word(src, off + image_off + b + i * 4)? != 0 {
                    return Err(Error::Dsp);
                }
            }
            for i in 0..nreloc {
                let r = word(src, off + reloc_off + i * RELOC_LEN + RELOC_OFFSET)?;
                if u64::from(r) < u64::from(b) + u64::from(len) && u64::from(r) + 6 > u64::from(b) {
                    return Err(Error::Dsp);
                }
            }
        }
        if records < control + 256 && control < records + 512 {
            return Err(Error::Dsp);
        }
    }
    // the range: image and bss to 8, then (version 3) every voice record's states, each rounded to 8
    let mut total = image
        .checked_add(bss)
        .and_then(|t| t.checked_add(7))
        .ok_or(Error::Dsp)?
        & !7;
    if version >= 3 {
        let mut i = 0;
        while i < nvoice {
            let at = off + voice_off + stride * i;
            let (state, count) = (
                word(src, at + VOICE_STATE_BYTES)?,
                word(src, at + VOICE_VOICES)?,
            );
            if state > MAX_STATE_BYTES || count > MAX_STATE_VOICES {
                return Err(Error::Dsp);
            }
            // both are bounded: the product is under 2^30
            total = total
                .checked_add(count * ((state + 7) & !7))
                .ok_or(Error::Dsp)?;
            i += 1;
        }
    }
    // version 4: the state of every effect (state_bytes at +8 of its record), rounded to 8
    let mut i = 0;
    while i < nfx {
        let state = word(src, off + fx_off + FX_LEN * i + FX_STATE)?;
        if state > MAX_STATE_BYTES {
            return Err(Error::Dsp);
        }
        total = total.checked_add((state + 7) & !7).ok_or(Error::Dsp)?;
        i += 1;
    }
    n.claim_if_absent(POOL_FX_SLOTS.0, POOL_FX_SLOTS.1, nfx)?;
    n.claim_if_absent(POOL_VOICE_ROWS.0, POOL_VOICE_ROWS.1, nvoice)?;
    n.arena_xfer = arena_block(image).ok_or(Error::Dsp)?;
    n.dsp_area = total.checked_add(GRANULE - 1).ok_or(Error::Dsp)? & !(GRANULE - 1);
    n.dsp_align = align;
    Ok(())
}

#[cfg(test)]
mod tests;
