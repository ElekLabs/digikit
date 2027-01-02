//! Where the four tables of a module are: found by their exports, the count and the stride judged.

use crate::{
    LoadedModule, Reason, RecordSizes, Refusal, Relocations, Table, TableFault, TableKind,
};
use dkheader::name_hash;
use dkrt_sdk::limits;

/// One table a module declares: which it is, its exports (the table and its count) and the most entries a module may have.
struct Declared {
    table: TableKind,
    names: (u32, u32),
    most: u32,
}

macro_rules! declared {
    ($table:ident, $name:literal, $most:expr) => {
        Declared {
            table: TableKind::$table,
            names: (name_hash($name), name_hash(concat!($name, "_count"))),
            most: $most as u32,
        }
    };
}

const TABLES: [Declared; 4] = [
    declared!(Machines, "dk_module_machines", limits::MACHINE_ROWS),
    declared!(Effects, "dk_module_effects", dkheader::MAX_FX),
    declared!(Parameters, "dk_module_parameters", limits::PARAM_ROWS),
    declared!(Pages, "dk_module_pages", limits::MACHINE_PAGES),
];

/// The tables the `exports` name, in the order of `TABLES`. No export for a table, or a count of 0, is no table; a count over its most, a table without its count, a stride
/// that was never given out and a table that does not lie whole inside the image are refused.
pub(super) fn find<R: Relocations>(
    memory: &LoadedModule<R>,
    exports: &[u8],
) -> Result<[Table; 4], Refusal> {
    let mut found = [Table::NONE; 4];
    for (declared, table) in TABLES.iter().zip(&mut found) {
        let refused = |reason| Refusal::of(declared.table, None, reason);
        let Some(first) = memory.export(exports, declared.names.0) else {
            continue;
        };
        let count_at = memory
            .export(exports, declared.names.1)
            .ok_or_else(|| refused(Reason::NotWhole))?;
        let sizes = RecordSizes::of(declared.table);
        let given = |stride, _count| if sizes.has(stride) { Ok(()) } else { Err(()) };
        *table = Table::read(memory, first, count_at, declared.most, given).map_err(|fault| {
            refused(match fault {
                TableFault::OverLimit(_) => Reason::OverLimit,
                TableFault::Refused(()) => Reason::BadStride,
                // the count or the first size does not read, or the entries leave the image
                _ => Reason::NotWhole,
            })
        })?;
    }
    Ok(found)
}
