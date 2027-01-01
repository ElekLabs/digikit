//! Parameter table rows of the run-time registry: the kind-free writers that machines, effect knobs and send knobs share
//! (docs/design/digikit-registry.md). They read the row layout from `rows_info` (`inf`, the words of `rows_info::w`).
//!
//! The crate is compiled into `machines.dks` and `fx.dks`; neither service needs the other. Each writes only the rows its adapter reserves: the machines service
//! the rows `core/rows` reserves (`P_DYN0` for `P_DYN_N` rows of `rows_info`), the fx service the blocks of the effect knobs and the send knobs (`block::block` of `rows_info`:
//! 8 rows for each effect row and the send rows). The blocks of the one parameter table are disjoint (`the_parameter_codes_of_machines_and_effects_are_disjoint_ranges_of_the_image` in the loader assembly tests).
#![no_std]
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::mem::{cstr_len, iw, wr32, FwMem};
pub mod block;
pub mod declared_entry;
pub mod gate;
mod param_blocks;
mod row_buf;
mod row_table;
pub mod rows_info;
mod scratch;
pub mod text_field;
pub use param_blocks::{
    image_tables, machine_types, page_rows, param_blocks, FX, MACHINE, PAGES, SEND, TYPES,
};
pub use row_buf::{PageRow, ParamRow, RowBuf, TypeRow, ROW_MAX, TYPE_ROW_MAX};
pub use row_table::RowTable;
use rows_info::{w, MACH_TEXT};
pub use scratch::Carver;

/// `ROWS`, the first word of `rows_info`, and the version of the layout this crate reads (2: the machine and page rows; 1 had the parameter rows only).
pub const ROWS_MAGIC: u32 = 0x524f_5753;
pub const ROWS_VERSION: u32 = 2;

/// The words of `rows_info` (`rows_info::w`), the table `core/rows` exports to the image's info table (`CoreApi::info`); null when the image has no such
/// table or it is not one.
pub unsafe fn rows_info<C: CoreApi>(core: &C) -> *const u32 {
    // hashed at build time: this runs for each row that is looked up
    let t = core.info(const { dkheader::name_hash("rows_info") });
    if t.is_null() || iw(t, w::MAGIC) != ROWS_MAGIC || iw(t, w::VERSION) != ROWS_VERSION {
        return core::ptr::null();
    }
    t
}

/// One parameter row from its lowering spec (the template's words, the record's values): the row's bytes for the table of the parameter rows, the table row first and the registry
/// row of core/rows behind it (the table's two columns).
pub unsafe fn lower_param_row(
    m: &impl FwMem,
    inf: *const u32,
    template: u32,
    slot: u32,
    min: u32,
    max: u32,
    def: u32,
    name: u32,
    short: u32,
) -> ParamRow {
    let table = iw(inf, w::P_TABLE);
    let size = iw(inf, w::PF_SIZE);
    let tpl = table + template * size;
    // values by spec code 0x100 ..: min, max, default, name, short, mirror index, kind word, 0x80 + slot, the slot itself, the framed index
    // (no `match`: a jump table would put data into the code section)
    let t = ((slot + 1) >> 2) & 1;
    let u = 1i32.wrapping_sub((slot >> 2) as i32);
    let kv = (0x10u32 + slot).wrapping_add((t as i32).wrapping_mul(u).wrapping_mul(0xffec) as u32);
    // code 0x109: the index of knob position `slot` on a device whose frame has groups and gaps (`[modules.frame]`), by repeated
    // subtraction (no division helper in the service)
    let (group, gap) = (iw(inf, w::MIRROR_GROUP), iw(inf, w::MIRROR_GAP));
    let (mut rest, mut groups) = (slot, 0u32);
    while group != 0 && rest >= group {
        rest -= group;
        groups += 1;
    }
    let framed = iw(inf, w::MIRROR_BASE) + slot + groups * gap;
    let vals: [u32; 16] = [
        min,
        max,
        def,
        name,
        short,
        25 + slot + (slot >> 2) * 2,
        (kv << 16) | (m.rd(tpl + 0x18) & 0xffff),
        0x80 + slot,
        slot,
        framed,
        0,
        0,
        0,
        0,
        0,
        0,
    ];
    // a device whose row is shorter than the recipe (13 words on a peer-CPU device) takes only the words its row has; a row longer than the recipe keeps zero words behind it
    let words = ((size / 4) as usize).min(rows_info::PARAM_RECIPE_WORDS);
    let mut row = ParamRow::new((size / 4) as usize);
    let mut i = 0;
    while i < words {
        let spec = iw(inf, w::SPEC + i);
        let v = if spec <= 0x3c {
            m.rd(tpl + spec)
        } else {
            vals[(spec as usize - 0x100) & 15]
        };
        row.set(i, v);
        i += 1;
    }
    // the registry row of core/rows is the table's second column (`machine_param_rows`, `fx_param_rows`, `send_param_rows`): name, short, then template, slot and the range from the
    // template offset on (an image whose registry words are not in `rows_info` has no such column)
    let at = (size / 4) as usize;
    if iw(inf, w::P_ROWS) != 0 && iw(inf, w::P_ROW_SIZE) != 0 {
        row.grow(iw(inf, w::P_ROW_SIZE) as usize / 4);
        let t = at + iw(inf, w::P_TEMPLATE_OFF) as usize / 4;
        let (a, b) = (at, at + 1);
        row.set(a, name);
        row.set(b, short);
        row.set(t, template);
        row.set(t + 1, slot);
        row.set(t + 2, min);
        row.set(t + 3, max);
        row.set(t + 4, def);
    }
    row
}

/// A parameter row for an effect knob (a block of `core/rows`): the lowering of `lower_param_row` with the kit's effect value index as the mirror index and the template's
/// own kind and key words (the reserved machine rows' `0x10 + slot` ids would collide with stock effect parameters).
pub unsafe fn lower_fx_param_row(
    m: &impl FwMem,
    inf: *const u32,
    template: u32,
    mirror: u32,
    min: u32,
    max: u32,
    def: u32,
    name: u32,
    short: u32,
) -> ParamRow {
    let mut row = lower_param_row(m, inf, template, 0, min, max, def, name, short);
    let table = iw(inf, w::P_TABLE);
    let tpl = table + template * iw(inf, w::PF_SIZE);
    row.set(1, mirror);
    row.set(6, m.rd(tpl + 0x18));
    row.set(7, m.rd(tpl + 0x1c));
    row
}

/// A parameter row for a send knob (a block of `core/rows`, finding 64): the lowering of `lower_fx_param_row` with the value class of `class` (the display, and no p-lock: the
/// value class of the kit's Delay rows) and the owner of the stock send row `owner_of` (so the firmware's own set and get reach the current track's Sound array at `mirror`),
/// and no CC and no NRPN (the row's word 6 is -1: `ParameterSet::vfunc_25` sends nothing).
pub unsafe fn lower_send_param_row(
    m: &impl FwMem,
    inf: *const u32,
    class: u32,
    owner_of: u32,
    mirror: u32,
    name: u32,
    short: u32,
) -> ParamRow {
    let mut row = lower_fx_param_row(m, inf, class, mirror, 0, 0x7f00, 0, name, short);
    let table = iw(inf, w::P_TABLE);
    let size = iw(inf, w::PF_SIZE);
    row.set(0, m.rd(table + owner_of * size));
    row.set(6, 0xffff_ffff);
    row
}

/// The address in the RAM copy of the parameter table (`P_TABLE` of `rows_info`) of the stock row at `row`, where `table` is the address of the stock table (both firmware
/// addresses, resolved by the port file). `None` for a null `inf` or table, a row that is not on a row boundary of the stock table, and a row at or above `P_FIRST`: only a
/// stock row has a stock address, the rows from `P_FIRST` on belong to the registry's writers.
unsafe fn stock_row(inf: *const u32, table: u32, row: u32) -> Option<u32> {
    if inf.is_null() || table == 0 || row < table {
        return None;
    }
    let size = iw(inf, w::PF_SIZE);
    let copy = iw(inf, w::P_TABLE);
    if size == 0
        || copy == 0
        || (row - table) % size != 0
        || (row - table) / size >= iw(inf, w::P_FIRST)
    {
        return None;
    }
    Some(copy + (row - table))
}

/// The minimum and the maximum of a stock row of the table's RAM copy (`None` for a row `stock_row` refuses).
pub unsafe fn stock_range(
    m: &impl FwMem,
    inf: *const u32,
    table: u32,
    row: u32,
) -> Option<(u32, u32)> {
    let at = stock_row(inf, table, row)?;
    Some((m.rd(at + 8), m.rd(at + 12)))
}

/// Set the minimum and the maximum of a stock row of the table's RAM copy (the words at +8 and +0xc of the row at the stock address `row`; `table` is the stock table's
/// address) and return the pair it held. `None`, nothing written, for a row `stock_row` refuses. The copy is the table every reader of the firmware uses after `core/rows`
/// repointed the stock references to it, so the new range is the one the firmware sees; the stock table in the image is not changed.
pub unsafe fn set_stock_range(
    m: &impl FwMem,
    inf: *const u32,
    table: u32,
    row: u32,
    min: u32,
    max: u32,
) -> Option<(u32, u32)> {
    let prev = stock_range(m, inf, table, row)?;
    let at = stock_row(inf, table, row)?;
    m.wr(at + 8, min);
    m.wr(at + 12, max);
    Some(prev)
}

/// Build a std::string representation {len, cap, refcount -1, chars, 0} at `rep` (upper-cased when `upper`); returns the chars' address in the device's space (`rep` is placed in
/// the host's map: a field of an owner, or a static the caller placed).
pub unsafe fn make_rep(rep: *mut u8, src: *const u8, upper: bool) -> u32 {
    let n = cstr_len(src, MACH_TEXT) as u32;
    wr32(rep, n);
    wr32(rep.add(4), n);
    wr32(rep.add(8), 0xffff_ffff);
    let mut i = 0;
    while i < n as usize {
        let c = *src.add(i);
        *rep.add(12 + i) = if upper && c.is_ascii_lowercase() {
            c - 32
        } else {
            c
        };
        i += 1;
    }
    *rep.add(12 + n as usize) = 0;
    DevAddr::of_ptr(rep.add(12)).get()
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests;
