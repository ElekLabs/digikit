//! Where a stock row lies: the runtime's copy of the parameter table, which holds the stock rows first.
use crate::StockRow;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_svc_rows::rows_info;
use dkrt_svc_rows::rows_info::w;

/// The stock row of `code`: `None` for no stock row, or an image without the parameter table.
///
/// # Safety
/// UI task only, with the bound core API.
pub unsafe fn row_of<'a, C: CoreApi>(core: &C, code: u32) -> Option<&'a StockRow> {
    // SAFETY: the caller's
    unsafe {
        let info = rows_info(core);
        if info.is_null() {
            return None;
        }
        let word = |at: usize| info.add(at).read();
        if code == 0 || code >= word(w::P_FIRST) || word(w::P_TABLE) == 0 {
            return None;
        }
        let row = word(w::P_TABLE) + code * word(w::PF_SIZE);
        Some(&*DevAddr::new(row).ptr::<StockRow>())
    }
}
