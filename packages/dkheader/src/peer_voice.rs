//! The packed machine voice of the peer voice host, the section of a `.dkm` that `patchkit pack` writes for a `peer.voice` object
//! (`packages/patchkit-module/src/peer_voice.rs`, the layout is `runtime/platform/peer-audio/src/peer/payload.h`). All words are big-endian: a
//! 92-byte header (ABI 4; ABI 3 has 88 bytes and no playhead word, and is read as well) and the position-independent code. The runtime does not read the voice: it hands the whole section, header included, to
//! the provider that owns the kind. This file only checks what the loader and the menu need before that.
//!
//! STOPGAP: the runtime session's payload routing by kind replaces the loader's use of it.

use crate::{Error, PackageHeader};

pub const MAGIC: u32 = u32::from_be_bytes(*b"DKPV");
pub const ABI: u32 = 4;
/// The ABI before the playhead: read as a voice without one.
pub const ABI_3: u32 = 3;
/// The header of the current ABI, the longest one.
pub const HEADER_BYTES: usize = 92;
pub const HEADER_BYTES_ABI_3: usize = 88;
/// The code a voice slot of the peer holds (`voice_code_bytes` of `[adapter.peer_audio]`).
pub const MAX_CODE_BYTES: usize = 0x2000;

const W_DEVICE: usize = 2;
const W_MACHINE_KEY: usize = 3;
const W_NOTE_ON: usize = 4;
const W_RENDER: usize = 5;
const W_CODE_BYTES: usize = 11;

pub fn has_magic(section: &[u8]) -> bool {
    section.starts_with(&MAGIC.to_be_bytes())
}

pub fn valid_code_len(len: usize) -> bool {
    (2..=MAX_CODE_BYTES).contains(&len) && len.is_multiple_of(2)
}

/// The header size of a payload of `abi`: none for an ABI that is not read.
pub fn header_bytes(abi: u32) -> Option<usize> {
    match abi {
        ABI => Some(HEADER_BYTES),
        ABI_3 => Some(HEADER_BYTES_ABI_3),
        _ => None,
    }
}

/// Whether a section of `len` bytes can be a voice of either ABI (the code length is valid after one of the headers). The header says which one: `Header::parse` decides.
pub fn section_len_fits(len: usize) -> bool {
    [HEADER_BYTES, HEADER_BYTES_ABI_3]
        .iter()
        .any(|header| valid_code_len(len.saturating_sub(*header)))
}

fn word(bytes: &[u8], index: usize) -> Option<u32> {
    let at = index.checked_mul(4)?;
    let w = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([w[0], w[1], w[2], w[3]]))
}

#[derive(Clone, Copy)]
pub struct Header {
    device: u32,
    machine_key: u32,
}

impl Header {
    /// Reads the header of a section of `section_size` bytes: magic, ABI, a device, entries inside the code and a code length that
    /// matches the section. The sizes of the machine are the host's to check.
    pub fn parse(bytes: &[u8], section_size: usize) -> Result<Self, Error> {
        let (Some(abi), Some(device), Some(machine_key)) = (
            word(bytes, 1),
            word(bytes, W_DEVICE),
            word(bytes, W_MACHINE_KEY),
        ) else {
            return Err(Error::PeerVoice);
        };
        let (Some(note_on), Some(render), Some(declared)) = (
            word(bytes, W_NOTE_ON),
            word(bytes, W_RENDER),
            word(bytes, W_CODE_BYTES),
        ) else {
            return Err(Error::PeerVoice);
        };
        let Some(header_bytes) = header_bytes(abi) else {
            return Err(Error::PeerVoice);
        };
        let code_len = section_size.saturating_sub(header_bytes);
        let entry_ok = |e: u32| (e as usize) < code_len && e.is_multiple_of(2);
        if !has_magic(bytes)
            || device == 0
            || !valid_code_len(code_len)
            || declared as usize != code_len
            || !entry_ok(note_on)
            || !entry_ok(render)
        {
            return Err(Error::PeerVoice);
        }
        Ok(Self {
            device,
            machine_key,
        })
    }

    pub fn device(&self) -> u32 {
        self.device
    }

    pub fn machine_key(&self) -> u32 {
        self.machine_key
    }

    pub(crate) fn check_table(&self, table: &[u8]) -> Result<(), Error> {
        check_machine_table(self.machine_key, table)
    }
}

/// A checked section: its header and the whole bytes (header included), which the provider gets.
pub struct Voice<'a> {
    header: Header,
    section: &'a [u8],
}

impl<'a> Voice<'a> {
    pub fn parse(section: &'a [u8], table: &[u8]) -> Result<Self, Error> {
        let header = Header::parse(section, section.len())?;
        header.check_table(table)?;
        Ok(Self { header, section })
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    /// The packed voice as the host wants it: header and code.
    pub fn section(&self) -> &'a [u8] {
        self.section
    }
}

/// The header table of a peer voice holds exactly the machine `machine_key` and no effect.
pub(crate) fn check_machine_table(machine_key: u32, table: &[u8]) -> Result<(), Error> {
    if table.len() > crate::table::BOOT_TABLE_MAX {
        return Err(Error::PeerVoice);
    }
    let keys = PackageHeader::parse(table).map_err(|_| Error::Register)?;
    if !keys.machine_keys().any(|k| k == machine_key)
        || keys.machine_keys().count() != 1
        || keys.fx_keys().next().is_some()
    {
        return Err(Error::PeerVoice);
    }
    Ok(())
}
