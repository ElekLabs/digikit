//! The pages each view of the effects shows: a pure rule over the placed effects, with no firmware access.
//!
//! A send effect has its amount under the track FX key (one send page for all of them) and its knobs under FUNC+FX after the stock pages; a master effect has its
//! knobs after the stock pages of FUNC+MOD. A view shows at most `MAX_PAGES` pages (its page dots), so a page past that is left out: the effect still runs.
use crate::route::Route;
use dkrt_abi::dsp::MAX_FX;

/// The most pages a view shows: the page dots that fit the screen.
pub const MAX_PAGES: usize = 8;

/// A view of the main screen that shows effect pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectView {
    /// The track FX key's view: the send amounts of the current track.
    Key,
    /// FUNC+FX: the send effects.
    Send,
    /// FUNC+MOD: the master effects.
    Master,
}

/// The views, in the order of `Placed`'s users.
pub const VIEWS: [EffectView; 3] = [EffectView::Key, EffectView::Send, EffectView::Master];

/// The placed effects and the page numbers that are theirs: page `first + k` is the knob page of effect row `k`, `first + slots` the send page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Placed {
    pub first: u32,
    pub slots: u32,
    /// The route of the effect in each row (`None`: no effect).
    pub routes: [Option<Route>; MAX_FX],
}

impl Placed {
    /// Is `page` a page of an effect or the send page (not a stock page)?
    pub fn owns(&self, page: u32) -> bool {
        page >= self.first && page <= self.first + self.slots
    }
}

/// The page numbers of one view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageList {
    pages: [u32; MAX_PAGES],
    len: usize,
}

impl PageList {
    pub fn as_slice(&self) -> &[u32] {
        &self.pages[..self.len]
    }

    /// Add `page`; a full list refuses it.
    pub fn push(&mut self, page: u32) -> bool {
        let Some(slot) = self.pages.get_mut(self.len) else {
            return false;
        };
        *slot = page;
        self.len += 1;
        true
    }
}

/// What `view` shows: its `stock` pages, then the pages of the placed effects in row order.
pub fn pages(view: EffectView, stock: &PageList, placed: &Placed) -> PageList {
    let mut list = *stock;
    let routes = placed.routes.iter().enumerate();
    match view {
        EffectView::Key => {
            if placed.routes.contains(&Some(Route::Send)) {
                list.push(placed.first + placed.slots);
            }
        }
        EffectView::Send | EffectView::Master => {
            let route = if view == EffectView::Send {
                Route::Send
            } else {
                Route::Master
            };
            for (k, _) in routes.filter(|(_, r)| **r == Some(route)) {
                list.push(placed.first + k as u32);
            }
        }
    }
    list
}

#[cfg(test)]
mod tests;
