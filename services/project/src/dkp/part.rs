//! The record part of a service inside the image: a section (`tag` 3 and up) of opaque bytes that one service owns. `part` reads them in place and `part_splice` replaces a range of them,
//! moving the sections behind. There is no second copy and no heap: the bytes the service sees are the image's own.
use super::*;
use core::ops::Range;
use dkrt_sdk::settings::{get32, put16, put32, shift};

/// Why a part call changed nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The image has no room for it: the bytes the splice would add and the bytes that are free now (`Room::free`).
    Full { wanted: usize, free: usize },
    /// The range is not inside the part, the tag is not a part's, or the part would pass 65535 bytes.
    Range,
    /// No project is current: the image is nobody's.
    Off,
}

fn section_of(b: &[u8], tag: u8) -> Option<Sec> {
    let used = get32(b, FMT.o_used()) as usize;
    let mut at = HEADER;
    while at < used {
        let s = sec_at(b, used, at)?;
        if s.tag == tag {
            return Some(s);
        }
        at = s.end;
    }
    None
}

/// The bytes of the part `tag`, empty when the image holds none (or the tag is not a part's).
pub fn part(b: &[u8], tag: u8) -> &[u8] {
    match section_of(b, tag) {
        Some(s) if tag >= TAG_PART_FIRST => &b[s.body..s.end],
        _ => &[],
    }
}

/// Replace `remove` bytes at `at` of the part `tag` by `insert` bytes; the range of the `insert` bytes in `b` comes back. They are the old bytes where the part kept its length and zeros
/// for what it added. The sections behind the part move; a part of no bytes has no section. Nothing changes when the answer is an error. The part may fill the image up to `AREA`.
pub fn part_splice(
    b: &mut [u8],
    tag: u8,
    at: usize,
    remove: usize,
    insert: usize,
) -> Result<Range<usize>, Refused> {
    if tag < TAG_PART_FIRST {
        return Err(Refused::Range);
    }
    let used = get32(b, FMT.o_used()) as usize;
    let old = section_of(b, tag);
    let old_len = old.map_or(0, |s| s.end - s.body);
    if at > old_len || remove > old_len - at {
        return Err(Refused::Range);
    }
    // each count is judged alone first: a sum of caller counts can wrap on 32 bits
    if insert > 0xffff {
        return Err(Refused::Range);
    }
    let new_len = old_len - remove + insert;
    if new_len > 0xffff {
        return Err(Refused::Range);
    }
    let old_total = if old.is_some() { 3 + old_len } else { 0 };
    let new_total = if new_len == 0 { 0 } else { 3 + new_len };
    let new_used = used - old_total + new_total;
    if new_used > used && new_used > AREA {
        return Err(Refused::Full {
            wanted: new_used - used,
            free: Room::free(used),
        });
    }
    let body = match old {
        None if new_len > 0 => {
            b[used] = tag;
            put16(b, used + 1, new_len as u32);
            used + 3
        }
        None => used,
        Some(s) if new_len == 0 => {
            shift(b, s.end, used, s.at);
            s.at
        }
        Some(s) => {
            shift(b, s.body + at + remove, used, s.body + at + insert);
            put16(b, s.at + 1, new_len as u32);
            s.body
        }
    };
    put32(b, FMT.o_used(), new_used as u32);
    let from = body + at;
    let mut i = from + remove.min(insert);
    while i < from + insert {
        b[i] = 0;
        i += 1;
    }
    Ok(from..from + insert)
}

#[cfg(test)]
mod tests;
