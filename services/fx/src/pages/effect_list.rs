//! The page list of the FX view.
use super::Pages;
use crate::effects::Effects;
use crate::image::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::iw;

impl Pages {
    /// Build the list the FX view gets: the stock pages, then the send effects, then the master effects, each in row order (FX routing: the send effects are the ones the track FX key
    /// has a page for). The count 0 keeps the stock list.
    pub(super) unsafe fn relist<C: CoreApi>(&self, core: &C, inf: *const u32, effects: &Effects) {
        let list = iw(inf, w::LIST);
        let stock = iw(inf, w::STOCK);
        // the stock count is the byte of `moveq N,D1` in the view builder
        let n_stock = core.rd8(iw(inf, w::STOCK_N) + 1);
        let cap = iw(inf, w::LIST_CAP);
        let mut n = 0;
        while n < n_stock && n < cap {
            core.wr(list + 4 * n, core.rd(stock + 4 * n));
            n += 1;
        }
        let mut pass = 0;
        while pass < 2 {
            let mut k = 0;
            while k < iw(inf, w::PAGES) as usize && k < MAX_FX {
                if effects.is_loaded(k) && n < cap && effects.is_send(k) == (pass == 0) {
                    core.wr(list + 4 * n, iw(inf, w::FIRST) + k as u32);
                    n += 1;
                }
                k += 1;
            }
            pass += 1;
        }
        // no page of ours: the count 0 keeps the stock list (the hook in the builder)
        core.wr(iw(inf, w::COUNT), if n == n_stock { 0 } else { n });
    }
}
