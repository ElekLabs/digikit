//! What a load answers when the platform table refuses one of an effect's parameter rows.
use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::{E_BUSY, E_PARAM_FULL};
use dkrt_svc_rows::RowTable;

/// The load status for the table `rows` refusing a row with `refused`. An effect's rows have places of their own, so the table answers `E_BUSY` for a place that is taken; with every row of
/// the table leased that is a full pool, and the load says so (`E_PARAM_FULL`). A taken place in a table that has a free row, and every other refusal, stays as the table gave it. The
/// tables are the service's own, and it holds no row of them without a module, so a row with no consumer is free.
pub(crate) fn of<C: CoreApi>(core: &C, rows: &RowTable, refused: i32) -> i32 {
    if refused != E_BUSY {
        return refused;
    }
    let first = rows.first();
    let mut at = first + rows.capacity();
    while at > first {
        at -= 1;
        if rows.consumer(core, at) == 0 {
            return refused;
        }
    }
    E_PARAM_FULL
}
