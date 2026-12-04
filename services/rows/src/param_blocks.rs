//! Where the platform tables of the parameter rows lie, as `rows_info` says: the machines' rows and the blocks of the effects and the sends. What `patchkit apply` writes into the
//! descriptors of the three `[[table]]` entries `machine_param_rows`, `fx_param_rows` and `send_param_rows` of `runtime/platform/rows/module.toml`, for a host test's image
//! (`FakeCore::place_param_blocks`). Each table has the row of the firmware's parameter table and, behind it, the row of the registry of `core/rows` (an image whose `rows_info` has no
//! registry words has the first column only).
use crate::block::block;
use crate::rows_info;
use crate::rows_info::w;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::iw;
use dkrt_abi::table_place::{ColumnPlace, TablePlace};

/// The names of the three tables.
pub const MACHINE: &str = "machine_param_rows";
pub const FX: &str = "fx_param_rows";
pub const SEND: &str = "send_param_rows";

/// The tables the `rows_info` of the image describes (a table of no rows has none): the machines', the effects' and the sends'.
pub fn param_blocks<C: CoreApi>(core: &C) -> [TablePlace; 3] {
    // SAFETY: `rows_info` returns the words of the image's table, or null
    unsafe { blocks_of(rows_info(core)) }
}

unsafe fn blocks_of(inf: *const u32) -> [TablePlace; 3] {
    if inf.is_null() {
        return [
            TablePlace::none(MACHINE),
            TablePlace::none(FX),
            TablePlace::none(SEND),
        ];
    }
    let stride = iw(inf, w::PF_SIZE);
    let stride = if stride == 0 { 60 } else { stride };
    let table = |name, first, rows, template, slot| {
        // the template row is the vacant value of the table row; the registry's gap row is the empty strings and the same template
        let mut t = TablePlace::new(name, first, rows).column(ColumnPlace::with_vacant_row(
            iw(inf, w::P_TABLE).wrapping_add(first * stride),
            stride as u16,
            (template as i32 - first as i32) as i16,
        ));
        let size = iw(inf, w::P_ROW_SIZE);
        if iw(inf, w::P_ROWS) != 0 && size != 0 {
            let mut gap = [0u32; 8];
            let off = iw(inf, w::P_TEMPLATE_OFF) as usize / 4;
            let (empty, n) = (iw(inf, w::EMPTY), (size as usize / 4).min(8));
            gap[0] = empty;
            gap[1] = empty;
            if off + 1 < 8 {
                gap[off] = template;
                gap[off + 1] = slot;
            }
            t = t.column(ColumnPlace::with_vacant_words(
                iw(inf, w::P_ROWS)
                    .wrapping_add(first.wrapping_sub(iw(inf, w::P_FIRST)).wrapping_mul(size)),
                size as u16,
                &gap[..n],
            ));
        }
        t
    };
    let blocks = |owner, name| match block(inf, owner) {
        Some(b) if b.rows != 0 => table(name, b.first, b.rows, b.template, 0),
        _ => TablePlace::none(name),
    };
    [
        if iw(inf, w::P_DYN_N) == 0 {
            TablePlace::none(MACHINE)
        } else {
            table(
                MACHINE,
                iw(inf, w::P_DYN0),
                iw(inf, w::P_DYN_N),
                iw(inf, w::RESERVE_TEMPLATE),
                iw(inf, w::SLOT_BASE),
            )
        },
        blocks(2, FX),
        blocks(3, SEND),
    ]
}

/// The name of the table of the machine-type rows.
pub const TYPES: &str = "machine_types";

/// The table of the machine-type rows as the `rows_info` of the image says (no table when the image reserves no machine types): the machine row of `core/rows` and the per-type tables
/// behind it that the device has, each placed at the row of the first run-time type, the row before it the vacant value (the gap row of every array).
pub fn machine_types<C: CoreApi>(core: &C) -> TablePlace {
    // SAFETY: `rows_info` returns the words of the image's table, or null
    unsafe {
        let inf = rows_info(core);
        if inf.is_null() || iw(inf, w::M_DYN_N) == 0 {
            return TablePlace::none(TYPES);
        }
        let first = iw(inf, w::M_DYN0);
        let column = |base: u32, stride: u32| {
            ColumnPlace::with_vacant_row(base.wrapping_add(first * stride), stride as u16, -1)
        };
        let size = iw(inf, w::M_ROW_SIZE);
        let mut t = TablePlace::new(TYPES, first, iw(inf, w::M_DYN_N)).column(column(
            iw(inf, w::M_ROWS).wrapping_sub(iw(inf, w::M_FIRST).wrapping_mul(size)),
            size,
        ));
        if iw(inf, w::NAMES) != 0 {
            t = t.column(column(iw(inf, w::NAMES), iw(inf, w::NAME_STRIDE)));
        }
        if iw(inf, w::PERMIT) != 0 {
            t = t.column(column(iw(inf, w::PERMIT), iw(inf, w::PERMIT_STRIDE)));
        }
        if iw(inf, w::PERTYPE) != 0 {
            t = t.column(column(iw(inf, w::PERTYPE), 1));
        }
        if iw(inf, w::PAGEMAP) != 0 {
            t = t.column(column(iw(inf, w::PAGEMAP), iw(inf, w::PAGEMAP_STRIDE)));
        }
        for table in [w::RAM_A, w::RAM_B, w::RAM_C] {
            if iw(inf, table) != 0 {
                t = t.column(column(iw(inf, table), 4 * iw(inf, w::RAM_LONGS)));
            }
        }
        t
    }
}

/// The name of the table of the page rows.
pub const PAGES: &str = "page_rows";

/// The table of the page rows as the `rows_info` of the image says (no table on a device that keeps its knobs in the machine row): one column, the reserved rows of the firmware's page
/// table from `PG_DYN0`, and the vacant value the gap row behind the last (`pages.gpg`), which holds the boot value of a free page row: the empty string for name and title, no knobs,
/// the track level code and the machine no type has.
pub fn page_rows<C: CoreApi>(core: &C) -> TablePlace {
    // SAFETY: `rows_info` returns the words of the image's table, or null
    unsafe {
        let inf = rows_info(core);
        if inf.is_null()
            || iw(inf, w::PG_ROWS) == 0
            || iw(inf, w::PG_ROW_SIZE) == 0
            || iw(inf, w::PG_DYN_N) == 0
        {
            return TablePlace::none(PAGES);
        }
        let (first, rows, size) = (
            iw(inf, w::PG_DYN0),
            iw(inf, w::PG_DYN_N),
            iw(inf, w::PG_ROW_SIZE),
        );
        TablePlace::new(PAGES, first, rows).column(ColumnPlace::with_vacant_row(
            iw(inf, w::PG_ROWS)
                .wrapping_add(first.wrapping_sub(iw(inf, w::PG_FIRST)).wrapping_mul(size)),
            size as u16,
            rows as i16,
        ))
    }
}

/// Every table of the parameter rows, the machine types and the page rows the image has.
pub fn image_tables<C: CoreApi>(core: &C) -> [TablePlace; 5] {
    let [m, f, s] = param_blocks(core);
    [m, f, s, machine_types(core), page_rows(core)]
}
