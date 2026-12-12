//! The line table of a relocatable ColdFire ELF: which source line each range of each executable section came from.
//!
//! The object is the merged one (`ld -r`) that a build made with line tables, before `strip` removed them. A DWARF line program of a
//! relocatable object holds section-relative addresses; the relocations of `.debug_line` say which section each `set_address` belongs to,
//! so each executable section gets a place in a virtual layout (its start is the sum of the sections before it) and the relocated words are
//! patched with that place, which gimli then reads as plain addresses. The result is `(section, start, end, file, line)` ranges.

use super::elf::{Hdr, bad};
use crate::error::*;
use gimli::{AttributeValue, DebugLine, DebugLineOffset, DebugLineStr, DebugStr, EndianSlice};
use object::elf;
use object::read::elf::{FileHeader, SectionHeader, Sym};
use std::collections::BTreeMap;

/// One range of an executable section and the source line it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineRange {
    pub section: String,
    /// Byte offsets in the section: `[start, end)`.
    pub start: u32,
    pub end: u32,
    /// An index into [`LineTable::files`].
    pub file: u32,
    pub line: u32,
}

#[derive(Clone, Debug, Default)]
pub struct LineTable {
    pub files: Vec<String>,
    pub ranges: Vec<LineRange>,
}

/// Where the rows of a discarded section are put: above all the code.
const NOWHERE: u32 = 0xFFFF_0000;

fn by_index_is_debug<'d>(
    secs: &object::read::elf::SectionTable<'d, Hdr>,
    e: object::BigEndian,
    index: usize,
) -> bool {
    secs.section(object::SectionIndex(index))
        .is_ok_and(|s| s.sh_flags(e) & elf::SHF_ALLOC == 0 && index != 0)
}

/// The source files (absolute as the compiler saw them) and ranges of an ELF object; empty when it has no line table.
pub fn line_table(blob: &[u8]) -> Result<LineTable> {
    let h = Hdr::parse(blob).map_err(bad)?;
    let e = h.endian().map_err(bad)?;
    let secs = h.sections(e, blob).map_err(bad)?;
    let mut by_name: BTreeMap<Vec<u8>, usize> = BTreeMap::new();
    let mut base: BTreeMap<usize, u32> = BTreeMap::new();
    let mut text: Vec<(u32, usize)> = vec![];
    let mut next = 0u32;
    for (i, s) in secs.iter().enumerate() {
        let name = secs.section_name(e, s).map_err(bad)?.to_vec();
        by_name.insert(name, i);
        if s.sh_flags(e) & elf::SHF_EXECINSTR != 0 && s.sh_size(e) > 0 {
            base.insert(i, next);
            text.push((next, i));
            next = next
                .checked_add((s.sh_size(e) + 15) & !15)
                .ok_or_else(|| err!("line table: the code is larger than 4 GiB"))?;
        }
    }
    let data = |name: &[u8]| -> Result<(usize, Vec<u8>)> {
        let Some(&i) = by_name.get(name) else {
            return Ok((usize::MAX, vec![]));
        };
        let s = secs.section(object::SectionIndex(i)).map_err(bad)?;
        Ok((i, s.data(e, blob).map_err(bad)?.to_vec()))
    };
    let (line_index, mut line) = data(b".debug_line")?;
    if line.is_empty() {
        return Ok(LineTable::default());
    }
    let (_, line_str) = data(b".debug_line_str")?;
    let (_, str_) = data(b".debug_str")?;
    let symtab = secs.symbols(e, blob, elf::SHT_SYMTAB).map_err(bad)?;
    for s in secs.iter() {
        let ty = s.sh_type(e);
        if (ty != elf::SHT_RELA && ty != elf::SHT_REL) || s.sh_info(e) as usize != line_index {
            continue;
        }
        let mut entries: Vec<(u32, u32, u32, i64)> = vec![];
        if ty == elf::SHT_RELA {
            if let Some((rels, _)) = s.rela(e, blob).map_err(bad)? {
                for r in rels {
                    entries.push((
                        r.r_offset.get(e),
                        r.r_sym(e),
                        r.r_type(e),
                        r.r_addend.get(e) as i64,
                    ));
                }
            }
        } else if let Some((rels, _)) = s.rel(e, blob).map_err(bad)? {
            for r in rels {
                entries.push((r.r_offset.get(e), r.r_sym(e), r.r_type(e), 0));
            }
        }
        for (offset, sym, rtype, addend) in entries {
            if rtype & 0xFF != 1 {
                continue; // only R_68K_32 holds an address or an offset of a string
            }
            let sym = symtab
                .symbol(object::SymbolIndex(sym as usize))
                .map_err(bad)?;
            let at = offset as usize;
            let Some(word) = line.get_mut(at..at + 4) else {
                return Err(err!("line table: a relocation lies outside .debug_line"));
            };
            let held = i64::from(u32::from_be_bytes([word[0], word[1], word[2], word[3]]));
            let target = sym.st_shndx(e) as usize;
            // a string of the debug sections (an offset), code (its place in the virtual layout), or a section that was discarded: the
            // linker leaves its rows in the table, pointing nowhere, and they must not land on a real section
            let place = match (base.get(&target), by_index_is_debug(&secs, e, target)) {
                (Some(place), _) => i64::from(*place),
                (None, true) => 0,
                (None, false) => i64::from(NOWHERE),
            };
            let value = place + sym.st_value(e) as i64 + addend + held;
            word.copy_from_slice(&(value as u32).to_be_bytes());
        }
    }
    let debug_line = DebugLine::new(&line, gimli::BigEndian);
    let debug_line_str = DebugLineStr::new(&line_str, gimli::BigEndian);
    let debug_str = DebugStr::new(&str_, gimli::BigEndian);
    let text_of = |addr: u32| {
        if addr >= next {
            return None;
        }
        let k = text.partition_point(|(b, _)| *b <= addr).checked_sub(1)?;
        Some((text[k].0, text[k].1))
    };
    let section_name = |i: usize| -> Result<String> {
        let s = secs.section(object::SectionIndex(i)).map_err(bad)?;
        Ok(String::from_utf8_lossy(secs.section_name(e, s).map_err(bad)?).into_owned())
    };
    let mut table = LineTable::default();
    let mut file_ids: BTreeMap<String, u32> = BTreeMap::new();
    let mut claimed: std::collections::BTreeSet<(String, u32)> = Default::default();
    let mut at = 0usize;
    while at + 4 <= line.len() {
        let unit_length =
            u32::from_be_bytes([line[at], line[at + 1], line[at + 2], line[at + 3]]) as usize;
        let program = debug_line
            .program(DebugLineOffset(at), 4, None, None)
            .map_err(|x| err!("line table: {x}"))?;
        at += 4 + unit_length;
        let mut rows = program.rows();
        let mut prev: Option<(u32, u32, u32)> = None; // (address, file, line) of the row that is open
        let mut sequence: Vec<LineRange> = vec![];
        while let Some((header, row)) = rows.next_row().map_err(|x| err!("line table: {x}"))? {
            let addr = row.address() as u32;
            if let Some((start, file, ln)) = prev.take()
                && addr > start
                && let Some((place, index)) = text_of(start)
            {
                sequence.push(LineRange {
                    section: section_name(index)?,
                    start: start - place,
                    end: addr.min(
                        place
                            + secs
                                .section(object::SectionIndex(index))
                                .map_err(bad)?
                                .sh_size(e),
                    ) - place,
                    file,
                    line: ln,
                });
            }
            if row.end_sequence() {
                // the linker keeps the first of the copies of a generic function and points the rows of the others at it: the first sequence
                // that reaches a place is the one of the code that is there
                if let Some(first) = sequence.first()
                    && claimed.insert((first.section.clone(), first.start))
                {
                    table.ranges.append(&mut sequence);
                }
                sequence.clear();
                continue;
            }
            let Some(line_no) = row.line() else { continue };
            let path = |attr: AttributeValue<EndianSlice<gimli::BigEndian>>| match attr {
                AttributeValue::String(s) => Some(s.to_string_lossy().into_owned()),
                AttributeValue::DebugLineStrRef(o) => debug_line_str
                    .get_str(o)
                    .ok()
                    .map(|s| s.to_string_lossy().into_owned()),
                AttributeValue::DebugStrRef(o) => debug_str
                    .get_str(o)
                    .ok()
                    .map(|s| s.to_string_lossy().into_owned()),
                _ => None,
            };
            let Some(file) = header.file(row.file_index()) else {
                continue;
            };
            let Some(name) = path(file.path_name()) else {
                continue;
            };
            let dir = file.directory(header).and_then(path).unwrap_or_default();
            let full = if name.starts_with('/') || dir.is_empty() {
                name
            } else {
                format!("{dir}/{name}")
            };
            let fresh = file_ids.len() as u32;
            let id = *file_ids.entry(full.clone()).or_insert(fresh);
            if id == fresh {
                table.files.push(full);
            }
            prev = Some((addr, id, line_no.get() as u32));
        }
    }
    table
        .ranges
        .sort_by(|a, b| (&a.section, a.start).cmp(&(&b.section, b.start)));
    Ok(table)
}
