//! Parameter table rows of the run-time registry: the kind-free writers that machines, effect knobs and send knobs share
//! (docs/design/digikit-registry.md). They read the row layout from `rows_info` (`inf`, the words of `rows_info::w`).
//!
//! The crate is compiled into `machines.dks` and `fx.dks`; neither service needs the other. Each writes only the rows its adapter reserves: the machines service
//! the rows `core/rows` reserves (`P_DYN0` for `P_DYN_N` rows of `rows_info`), the fx service the blocks of the effect knobs and the send knobs (`block::block` of `rows_info`:
//! 8 rows for each effect row and the send rows). The blocks of the one parameter table are disjoint (`the_parameter_codes_of_machines_and_effects_are_disjoint_ranges_of_the_image` in the loader assembly tests).
#![no_std]
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::{cstr_len, iw, wr32, FwMem};
pub mod block;
pub mod builder;
mod param_blocks;
mod row_buf;
mod row_table;
pub mod rows_info;
mod scratch;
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
    let t = core.info(dkheader::name_hash("rows_info"));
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

/// Build a std::string representation {len, cap, refcount -1, chars, 0} at `rep` (upper-cased when `upper`); returns the
/// chars' address.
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
    rep as u32 + 12
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_firmware_string_holds_length_capacity_refcount_and_the_characters() {
        let mut rep = [0xaau8; 64];
        let chars = unsafe { make_rep(rep.as_mut_ptr(), b"Name\0".as_ptr(), false) };
        assert_eq!(
            chars,
            rep.as_ptr() as usize as u32 + 12,
            "the address of the characters"
        );
        assert_eq!(rep[..12], [0, 0, 0, 4, 0, 0, 0, 4, 0xff, 0xff, 0xff, 0xff]);
        assert_eq!(&rep[12..17], b"Name\0");
        let mut up = [0u8; 64];
        unsafe { make_rep(up.as_mut_ptr(), b"Name 2\0".as_ptr(), true) };
        assert_eq!(&up[12..19], b"NAME 2\0");
    }

    #[test]
    fn a_stock_row_of_the_copy_takes_a_range_and_gives_back_the_old_one() {
        use dkrt_test_support::FakeCore;
        // the stock table at 0x1000 (60-byte rows), its copy at 0x8000; registry rows from code 100 on
        let mut core = FakeCore::new();
        let mut t = std::vec![0u32; 90];
        t[w::P_TABLE] = 0x8000;
        t[w::PF_SIZE] = 60;
        t[w::P_FIRST] = 100;
        core.set_rows_info(t);
        let inf = unsafe { rows_info(&core) };
        let row = |code: u32| 0x1000 + 60 * code;
        unsafe {
            core.wr(0x8000 + 60 * 79 + 8, 0);
            core.wr(0x8000 + 60 * 79 + 12, 0x600);
            let prev = set_stock_range(&core, inf, 0x1000, row(79), 0, 0xe00);
            assert_eq!(prev, Some((0, 0x600)), "the pair that was there");
            assert_eq!(core.rd(0x8000 + 60 * 79 + 12), 0xe00, "the copy changed");
            assert_eq!(core.rd(row(79) + 12), 0, "the stock address is not written");
            // the pair goes back
            assert_eq!(
                set_stock_range(&core, inf, 0x1000, row(79), 0, 0x600),
                Some((0, 0xe00))
            );
            assert_eq!(core.rd(0x8000 + 60 * 79 + 12), 0x600);
        }
    }

    /// A peer-CPU device's row has 13 words; a registry of `core/rows` in `rows_info` gives the row 7 more, behind them.
    #[test]
    fn a_short_parameter_row_has_only_the_words_its_device_has_and_the_registry_row_follows() {
        use dkrt_test_support::FakeCore;
        let mut core = FakeCore::new();
        let mut t = std::vec![0u32; w::WORDS];
        t[w::P_TABLE] = 0x8000;
        t[w::PF_SIZE] = 52;
        t[w::P_FIRST] = 1;
        t[w::SPEC + 1] = 0x108;
        t[w::SPEC + 12] = 0x104;
        core.set_rows_info(t.clone());
        let inf = unsafe { rows_info(&core) };
        unsafe {
            let row = lower_param_row(&core, inf, 0, 37, 0, 0xf00, 0x500, 0x9100, 0x9120);
            assert_eq!(row.bytes().len(), 52, "the stride of the device's row");
            assert_eq!(row.word(1), 37);
            assert_eq!(row.word(12), 0x9120);
            assert_eq!(row.word(13), 0, "no word past the row");
            // the lowering writes nothing: the owner of the table does
            assert!(core.mem.borrow().is_empty());
        }
        // with the registry: name, short, then the template, slot and range from the template offset on (28 bytes)
        t[w::P_ROWS] = 0x9000;
        t[w::P_ROW_SIZE] = 28;
        t[w::P_TEMPLATE_OFF] = 8;
        core.set_rows_info(t);
        let inf = unsafe { rows_info(&core) };
        unsafe {
            let row = lower_param_row(&core, inf, 0, 37, 0, 0xf00, 0x500, 0x9100, 0x9120);
            assert_eq!(row.bytes().len(), 52 + 28);
            assert_eq!(row.word(12), 0x9120, "the table row is as before");
            assert_eq!(
                [13, 14, 15, 16, 17, 18, 19].map(|i| row.word(i)),
                [0x9100, 0x9120, 0, 37, 0, 0xf00, 0x500]
            );
        }
    }

    #[test]
    fn a_row_that_is_not_stock_and_a_missing_table_are_refused_without_a_write() {
        use dkrt_test_support::FakeCore;
        let mut core = FakeCore::new();
        let mut t = std::vec![0u32; 90];
        t[w::P_TABLE] = 0x8000;
        t[w::PF_SIZE] = 60;
        t[w::P_FIRST] = 100;
        core.set_rows_info(t);
        let inf = unsafe { rows_info(&core) };
        unsafe {
            // a registry row (code 100), a row off the 60-byte grid, below the table, no stock table
            for row in [0x1000 + 60 * 100, 0x1000 + 61, 0x0fff] {
                assert_eq!(
                    set_stock_range(&core, inf, 0x1000, row, 1, 2),
                    None,
                    "{row:#x}"
                );
            }
            assert_eq!(set_stock_range(&core, inf, 0, 0x1000, 1, 2), None);
            // the image has no registry table
            assert_eq!(
                set_stock_range(&core, core::ptr::null(), 0x1000, 0x1000, 1, 2),
                None
            );
            assert!(core.mem.borrow().is_empty(), "nothing was written");
        }
    }
}
