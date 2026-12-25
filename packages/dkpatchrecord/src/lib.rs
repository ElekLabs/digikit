//! dkpatchrecord: the patch record `DKPR` of a patched image, below patchkit.
//!
//! [`record`] is the format (patchkit writes it); [`find`] is the one reader: it finds the record in the decoded MAIN OS
//! ([`chain`]) and in the SHARC+ boot stream ([`stream`]). The emulator's boot reads a patched image through it, so a
//! change to patchkit does not touch what boots stock firmware.

#[macro_use]
pub mod error;
pub mod chain;
pub mod record;
pub mod stream;

pub use error::{Error, Result};
pub use record::Record;

/// The `DKPR` record of an image: the first expansion segment of MAIN (`main`: its decoded bytes and load address), or a
/// non-fill block of the DSP stream (`dsp`: its decoded bytes), which wins when both exist.
pub fn find(main: Option<(&[u8], u64)>, dsp: Option<&[u8]>) -> Result<Option<Record>> {
    let mut found = None;
    if let Some((main, base)) = main {
        found = find_in_main(main, base)?;
    }
    if let Some(dsp) = dsp
        && let Some(record) = find_in_stream(dsp)?
    {
        found = Some(record);
    }
    Ok(found)
}

/// The record in the first expansion segment of MAIN (`main` loaded at `base`).
pub fn find_in_main(main: &[u8], base: u64) -> Result<Option<Record>> {
    let segs = chain::read_segments(main, base)?;
    match segs.first() {
        Some((_, payload, _)) if payload.starts_with(record::MAGIC) => {
            Ok(Some(Record::decode(payload)?))
        }
        _ => Ok(None),
    }
}

/// The record in a non-fill block of the SHARC+ boot stream `dsp`.
pub fn find_in_stream(dsp: &[u8]) -> Result<Option<Record>> {
    let blocks = stream::blocks(dsp)?;
    let mut found = None;
    for b in blocks.iter().filter(|b| !b.fill() && b.count >= 4) {
        if &dsp[b.payload_offset..b.payload_offset + 4] == record::MAGIC {
            let end = b.payload_offset + b.count as usize;
            found = Some(Record::decode(&dsp[b.payload_offset..end])?);
        }
    }
    Ok(found)
}
