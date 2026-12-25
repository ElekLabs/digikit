//! The row of `machine_types` of a run-time machine type: the machine row of `core/rows` and, behind it, the firmware's per-type tables: the names, the permission longs, the per-type
//! byte, the page map and the boot-built reverse maps (the three RAM tables). `core/rows` reserves a row of each for every run-time type and says in `rows_info` where it is and how wide
//! (words `NAMES` to `PERTYPE`, `PAGEMAP` and words 110 to 119); a table the device does not have has address 0 and is no column. `lower` builds the bytes of the whole row for a machine
//! or for the placeholder of an absent one; the service gives them to the platform table (`add_at`, `hold`, `park`), which writes the columns (the machine row last, it publishes the type) and
//! vacates them (the gap row of each column). One path serves every device: the columns are the descriptor's, in its order.
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::iw;
use dkrt_svc_rows::rows_info::w;
use dkrt_svc_rows::{RowTable, TypeRow};

/// The boot-built reverse maps of the firmware: the long of (type, key) holds the parameter code. The third column is the word of `rows_info` with the key of the map's first
/// long, the first is where the stock builder (`FUN_400a5ec4` of the peer-CPU device's firmware) reads the key from a parameter row: the row's word 1 (the index of the parameter in the machine's
/// frame), the high halfword of its word 6, its word 7.
const BY_SLOT: u32 = 0;
const BY_KIND: u32 = 1;
const BY_KEY: u32 = 2;
const MAPS: [(u32, usize, usize); 3] = [
    (BY_SLOT, w::RAM_A, w::RAM_KEY_A),
    (BY_KIND, w::RAM_B, w::RAM_KEY_B),
    (BY_KEY, w::RAM_C, w::RAM_KEY_C),
];

/// What a machine's row holds that no clone or gap row gives it. The words are the ones `core/rows` names (`O_*` of `rows_info`); a row is published by its name pointer, which is the
/// machine row's own word.
pub(crate) struct Machine<'a> {
    /// The stock type whose names, permission, byte and page map the machine takes.
    pub clone: u32,
    pub pos: u32,
    pub own: u32,
    /// The firmware string representations of the long and short name (`O_LONG`, `O_SHORT`), and the pointers `O_SNAME` and `O_NAME` hold.
    pub long: u32,
    pub short: u32,
    pub sname: u32,
    pub name: u32,
    /// The words of the machine's knobs (descriptor fields f0 and on) and the field after them, the level.
    pub fields: &'a [u32],
    pub level: u32,
    /// The two strings of the names column (long, short): the row's own buffers.
    pub names: (u32, u32),
    /// The parameter codes of the machine's knobs (0: none), whose rows (in `params`) the reverse maps and the page map name.
    pub knob_codes: &'a [u32],
    /// A placeholder: its page map is the gap row's and it has no reverse map.
    pub placeholder: bool,
}

/// A word at byte `at` of the row (the columns are not word aligned behind the one-byte column).
fn put(row: &mut TypeRow, at: usize, v: u32) {
    row.set_at(at, &v.to_be_bytes());
}

/// The row being built and the byte where the next column begins: the columns are walked in the descriptor's order.
struct Row {
    row: TypeRow,
    at: usize,
}

impl Row {
    /// The next column of `n` bytes, given by `f` (the bytes of the column, a slice of the row).
    fn column(&mut self, n: u32, f: impl FnOnce(&mut TypeRow, usize)) {
        if n != 0 {
            f(&mut self.row, self.at);
            self.at += n as usize;
        }
    }
}

/// Bytes of the whole row of type `ty`: the strides of the columns of the descriptor together (the machine row, then the names, the permission, the byte, the page map and the three
/// reverse maps that the device has).
pub(crate) unsafe fn row_bytes(inf: *const u32) -> usize {
    let maps = if iw(inf, w::RAM_A) != 0 {
        4 * iw(inf, w::RAM_LONGS)
    } else {
        0
    };
    (iw(inf, w::M_ROW_SIZE)
        + if iw(inf, w::NAMES) != 0 {
            iw(inf, w::NAME_STRIDE)
        } else {
            0
        }
        + if iw(inf, w::PERMIT) != 0 {
            iw(inf, w::PERMIT_STRIDE)
        } else {
            0
        }
        + if iw(inf, w::PERTYPE) != 0 { 1 } else { 0 }
        + if iw(inf, w::PAGEMAP) != 0 {
            iw(inf, w::PAGEMAP_STRIDE)
        } else {
            0
        }
        + MAPS.iter().filter(|m| iw(inf, m.1) != 0).count() as u32 * maps) as usize
}

/// A word of the parameter row of `code`: a run-time row is the table's (`params`), a stock one the firmware's own, read where it lies.
unsafe fn param_word<C: CoreApi>(
    core: &C,
    inf: *const u32,
    params: &RowTable,
    code: u32,
    i: u32,
) -> u32 {
    if code >= params.first() && code - params.first() < params.capacity() {
        params.word(core, code, i as usize)
    } else {
        core.rd(iw(inf, w::P_TABLE) + code * iw(inf, w::PF_SIZE) + 4 * i)
    }
}

/// The names column: the words of the clone's row, the long and the short name in place of its first two.
unsafe fn names<C: CoreApi>(
    core: &C,
    inf: *const u32,
    clone: u32,
    long: u32,
    short: u32,
    row: &mut TypeRow,
    at: usize,
) {
    let (names, stride) = (iw(inf, w::NAMES), iw(inf, w::NAME_STRIDE));
    let mut off = 0;
    while off < stride {
        let v = if off == 0 {
            long
        } else if off == 4 {
            short
        } else {
            core.rd(names + stride * clone + off)
        };
        put(row, at + off as usize, v);
        off += 4;
    }
}

/// The permission column: the clone's longs.
unsafe fn permit<C: CoreApi>(core: &C, inf: *const u32, clone: u32, row: &mut TypeRow, at: usize) {
    let (permit, stride) = (iw(inf, w::PERMIT), iw(inf, w::PERMIT_STRIDE));
    let mut off = 0;
    while off < stride {
        put(
            row,
            at + off as usize,
            core.rd(permit + stride * clone + off),
        );
        off += 4;
    }
}

/// The page map column: the words of the clone's row, where a word names a parameter of the clone, the machine's parameter at the same slot (`knobs`, its rows' codes) or else the
/// empty word of the gap row below the run-time range. A placeholder has the gap row.
unsafe fn page_map<C: CoreApi>(
    core: &C,
    inf: *const u32,
    params: &RowTable,
    m: &Machine,
    row: &mut TypeRow,
    at: usize,
) {
    let (map, stride) = (iw(inf, w::PAGEMAP), iw(inf, w::PAGEMAP_STRIDE));
    let gap = iw(inf, w::M_DYN0) - 1;
    let none = core.rd(map + stride * gap);
    let rows = iw(inf, w::P_DYN0) + iw(inf, w::P_DYN_N);
    let mut off = 0;
    while off < stride {
        let mut out = core.rd(map + stride * gap + off);
        if !m.placeholder {
            let v = core.rd(map + stride * m.clone + off);
            out = v;
            if v != none && v < rows && param_word(core, inf, params, v, 0) == m.clone {
                let slot = param_word(core, inf, params, v, 1);
                out = none;
                for &c in m.knob_codes {
                    if c != 0 && param_word(core, inf, params, c, 1) == slot {
                        out = c;
                    }
                }
            }
        }
        put(row, at + off as usize, out);
        off += 4;
    }
}

/// The stock builder's writes for the parameter rows of the machine's knobs: a long of each map the row's key reaches. A placeholder has empty maps.
unsafe fn maps<C: CoreApi>(
    core: &C,
    inf: *const u32,
    params: &RowTable,
    m: &Machine,
    row: &mut TypeRow,
    at: usize,
) {
    let longs = iw(inf, w::RAM_LONGS);
    let mut at = at;
    for (map, table, key) in MAPS {
        if iw(inf, table) == 0 {
            continue;
        }
        if !m.placeholder {
            for &code in m.knob_codes {
                if code == 0 {
                    continue;
                }
                // no `match`: a jump table would put data into the code section
                let index = if map == BY_SLOT {
                    param_word(core, inf, params, code, 1).wrapping_sub(iw(inf, key))
                } else if map == BY_KIND {
                    // a halfword key is compared as one (a key of -1 reaches nothing)
                    let kind = (param_word(core, inf, params, code, 6) >> 16) as u16;
                    kind.wrapping_sub(iw(inf, key) as u16) as u32
                } else {
                    param_word(core, inf, params, code, 7).wrapping_sub(iw(inf, key))
                };
                if index < longs {
                    put(row, at + 4 * index as usize, code);
                }
            }
        }
        at += 4 * longs as usize;
    }
}

/// The address of the gap row of the machine rows: the row before the first run-time type, which is what a free row holds.
unsafe fn gap_row(inf: *const u32) -> u32 {
    iw(inf, w::M_ROWS).wrapping_add(
        iw(inf, w::M_DYN0)
            .wrapping_sub(1)
            .wrapping_sub(iw(inf, w::M_FIRST))
            .wrapping_mul(iw(inf, w::M_ROW_SIZE)),
    )
}

/// The position a free row has: not in the list.
pub(crate) unsafe fn gap_position<C: CoreApi>(core: &C, inf: *const u32) -> u32 {
    core.rd(gap_row(inf) + iw(inf, w::O_POS))
}

/// The bytes of the row of `machine_types` for type `ty` and the machine `m`: the columns of the device's descriptor one after the other, the machine row first. The machine row starts
/// as the gap row (a word of the registry's that `m` does not name keeps the free value), so a row that is vacated and one that is built differ only in what the machine names.
///
/// # Safety
/// `inf` is the image's `rows_info`; `ty` is a run-time type; `knob_codes` are rows of `params` or of the stock table.
pub(crate) unsafe fn lower<C: CoreApi>(
    core: &C,
    inf: *const u32,
    params: &RowTable,
    m: &Machine,
) -> TypeRow {
    let size = iw(inf, w::M_ROW_SIZE);
    let mut r = Row {
        row: TypeRow::zeroed(row_bytes(inf)),
        at: 0,
    };
    // the machine row: the gap row's words, then the machine's
    let gap = gap_row(inf);
    r.column(size, |row, at| {
        let mut off = 0;
        while off < size {
            put(row, at + off as usize, core.rd(gap + off));
            off += 4;
        }
        let mut set = |off: usize, v: u32| put(row, at + off, v);
        let f0 = iw(inf, w::O_F0) as usize;
        for (j, &f) in m.fields.iter().enumerate() {
            set(f0 + 4 * j, f);
        }
        set(f0 + 4 * m.fields.len(), m.level);
        set(iw(inf, w::O_CLONE) as usize, m.clone);
        set(iw(inf, w::O_POS) as usize, m.pos);
        set(iw(inf, w::O_OWN) as usize, m.own);
        set(iw(inf, w::O_LONG) as usize, m.long);
        set(iw(inf, w::O_SHORT) as usize, m.short);
        set(iw(inf, w::O_SNAME) as usize, m.sname);
        set(iw(inf, w::O_NAME) as usize, m.name);
    });
    // a placeholder's tables are those of type 0 (the stock first machine), a machine's those of its clone
    let from = if m.placeholder { 0 } else { m.clone };
    if iw(inf, w::NAMES) != 0 {
        r.column(iw(inf, w::NAME_STRIDE), |row, at| {
            names(core, inf, from, m.names.0, m.names.1, row, at)
        });
    }
    if iw(inf, w::PERMIT) != 0 {
        r.column(iw(inf, w::PERMIT_STRIDE), |row, at| {
            permit(core, inf, from, row, at)
        });
    }
    if iw(inf, w::PERTYPE) != 0 {
        r.column(1, |row, at| {
            row.set_at(at, &[core.rd8(iw(inf, w::PERTYPE) + from) as u8])
        });
    }
    if iw(inf, w::PAGEMAP) != 0 {
        r.column(iw(inf, w::PAGEMAP_STRIDE), |row, at| {
            page_map(core, inf, params, m, row, at)
        });
    }
    if iw(inf, w::RAM_A) != 0 {
        // the three maps follow one another, `RAM_LONGS` longs each
        let n = 4 * iw(inf, w::RAM_LONGS) as usize;
        let at = r.at;
        maps(core, inf, params, m, &mut r.row, at);
        r.at += MAPS.iter().filter(|m| iw(inf, m.1) != 0).count() * n;
    }
    r.row
}

#[cfg(test)]
mod tests;
