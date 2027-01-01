//! [`StockRows`]: where the stock rows lie: the runtime's copy of the parameter table, which holds the stock rows first.
use crate::StockRow;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_svc_rows::rows_info;
use dkrt_svc_rows::rows_info::w;

/// The stock rows, found once: the image names the table, and the search for that name costs more than a row. The table's own words are read for each row.
#[derive(Clone, Copy, Debug)]
pub struct StockRows {
    /// `rows_info` of the image; `None` on an image without the parameter table.
    info: Option<DevAddr>,
}

impl StockRows {
    /// No rows: for a reader of the firmware that asks for none.
    pub const NONE: StockRows = StockRows { info: None };

    /// # Safety
    /// With the bound core API.
    pub unsafe fn of<C: CoreApi>(core: &C) -> StockRows {
        // SAFETY: the caller's
        let info = unsafe { rows_info(core) };
        StockRows {
            info: (!info.is_null()).then(|| DevAddr::of_ptr(info)),
        }
    }

    /// The stock row of `code`: `None` for no stock row.
    ///
    /// # Safety
    /// UI task only, in the image that [`StockRows::of`] read.
    pub unsafe fn row<'a>(&self, code: u32) -> Option<&'a StockRow> {
        let info = self.info?.ptr::<u32>();
        // SAFETY: `rows_info` is a table of the image, and `row` is a row of the table it names
        unsafe {
            let word = |at: usize| info.add(at).read();
            if code == 0 || code >= word(w::P_FIRST) || word(w::P_TABLE) == 0 {
                return None;
            }
            let row = word(w::P_TABLE) + code * word(w::PF_SIZE);
            Some(&*DevAddr::new(row).ptr::<StockRow>())
        }
    }
}

/// [`StockRows::row`] for a caller that looks up one row now and then.
///
/// # Safety
/// UI task only, with the bound core API.
pub unsafe fn row_of<'a, C: CoreApi>(core: &C, code: u32) -> Option<&'a StockRow> {
    // SAFETY: the caller's
    unsafe { StockRows::of(core).row(code) }
}
