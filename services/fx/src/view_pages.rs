//! `ViewPages`: makes the page lists of the three live effect views equal to `page_plan`.
//!
//! A `ParameterPageView` holds its page numbers in a `std::vector<u32>`. The stock vector is as long as the stock list, so the first change to a view moves it into a buffer
//! of `MAX_PAGES` words from the firmware's `operator new` (the view's destructor frees what `begin` names), and every later change is written into that buffer.
//! Nothing is ever freed here: the BgWorker task calls `setPage(0)` and reads the current page while a project loads, it runs below the UI task, and it can be preempted
//! between its read of `begin` and its use. The stock buffer it may still hold stays as it was (at most one small block for each view until the next boot), and ours
//! never moves.
//!
//! The four words (begin, end, cap, index) are read, computed and written with interrupts masked, so that a `setPage(0)` of the BgWorker lands before that step or
//! after it and is never lost. The stock pages are read from the view itself: no copy of a stock list is kept, and a view that was built again gets the effects' pages
//! at the next run.
//!
//! Every open of a view sets page 0, so keeping the shown page matters only while the view is open.
use crate::page_plan::{pages, EffectView, PageList, Placed, MAX_PAGES, VIEWS};
use dkrt_abi::core_api::CoreApi;
mod facts;
mod firmware;
pub use facts::ViewFacts;

/// The firmware calls a change of a view takes.
pub trait ViewCalls {
    /// `operator new`: 0 when the heap has no block.
    fn alloc(&mut self, bytes: u32) -> u32;
    /// The view's `setPage`: the master view has its own.
    fn set_page(&mut self, kind: EffectView, view: u32, index: u32);
    fn invalidate(&mut self, view: u32);
}

/// The calls of this build: into the service file on the ColdFire, none on a host (which has no views).
pub struct Firmware;

/// The owner of the page lists of the effect views. It holds where the firmware keeps them and nothing of what is in them.
pub struct ViewPages {
    facts: ViewFacts,
}

impl ViewPages {
    pub fn new(facts: ViewFacts) -> ViewPages {
        ViewPages { facts }
    }

    /// Make every live view show what `placed` gives it. Nothing happens while the main screen is not built or a view is not the class it is taken for; a view
    /// that shows its list already is not touched, and one that finds no memory keeps its stock list until a later call. Safe to repeat.
    ///
    /// # Safety
    /// The UI task runs it; the facts are the port's.
    pub unsafe fn apply<C: CoreApi, F: ViewCalls>(
        &self,
        core: &C,
        firmware: &mut F,
        placed: &Placed,
    ) {
        let Some(views) = self.views(core) else {
            return;
        };
        for (kind, view) in VIEWS.into_iter().zip(views) {
            self.apply_one(core, firmware, kind, view, placed);
        }
    }

    unsafe fn views<C: CoreApi>(&self, core: &C) -> Option<[u32; 3]> {
        if self.facts.main == 0 {
            return None;
        }
        let main = core.rd(self.facts.main);
        if main == 0 {
            return None;
        }
        let views = self.facts.view_at.map(|at| core.rd(main + at));
        for (view, vptr) in views.iter().zip(self.facts.vptr) {
            if *view == 0 || core.rd(*view) != vptr {
                return None;
            }
        }
        Some(views)
    }

    unsafe fn apply_one<C: CoreApi, F: ViewCalls>(
        &self,
        core: &C,
        firmware: &mut F,
        kind: EffectView,
        view: u32,
        placed: &Placed,
    ) {
        let at = self.facts;
        if change(&self.facts, core, kind, view, placed).is_none() {
            return;
        }
        // the allocation may wait for the heap, so it comes before the view is read for good
        let room = core
            .rd(view + at.cap_at)
            .wrapping_sub(core.rd(view + at.begin_at))
            / 4;
        let buffer = if room < MAX_PAGES as u32 {
            match firmware.alloc(4 * MAX_PAGES as u32) {
                0 => return,
                b => b,
            }
        } else {
            0
        };
        let mask = core.irq_mask();
        let moved = self.store(core, kind, view, placed, buffer);
        core.irq_restore(mask);
        if moved {
            firmware.set_page(kind, view, core.rd(view + at.index_at));
        }
        firmware.invalidate(view);
    }

    /// Write the new list into `buffer` (0: the view's own) and keep the shown page by number, else the one before it. True when the view shows another page now.
    unsafe fn store<C: CoreApi>(
        &self,
        core: &C,
        kind: EffectView,
        view: u32,
        placed: &Placed,
        buffer: u32,
    ) -> bool {
        let at = self.facts;
        let Some((now, want)) = change(&self.facts, core, kind, view, placed) else {
            return false;
        };
        let (now, want) = (now.as_slice(), want.as_slice());
        let index = (core.rd(view + at.index_at) as usize).min(now.len() - 1);
        let shown = now[index];
        let begin = if buffer != 0 {
            buffer
        } else {
            core.rd(view + at.begin_at)
        };
        // the words past the end repeat the last page: a reader with an index from before this step still reads a page
        for i in 0..MAX_PAGES {
            core.wr(begin + 4 * i as u32, want[i.min(want.len() - 1)]);
        }
        core.wr(view + at.begin_at, begin);
        core.wr(view + at.end_at, begin + 4 * want.len() as u32);
        core.wr(view + at.cap_at, begin + 4 * MAX_PAGES as u32);
        let shows = now[..=index]
            .iter()
            .rev()
            .find_map(|p| want.iter().position(|w| w == p))
            .unwrap_or(0);
        core.wr(view + at.index_at, shows as u32);
        want[shows] != shown
    }
}

/// The view's list now, and what it should be (`None`: they are the same, or the view holds no list this can read).
unsafe fn change<C: CoreApi>(
    facts: &ViewFacts,
    core: &C,
    kind: EffectView,
    view: u32,
    placed: &Placed,
) -> Option<(PageList, PageList)> {
    let begin = core.rd(view + facts.begin_at);
    let count = (core.rd(view + facts.end_at).wrapping_sub(begin) / 4) as usize;
    if count == 0 || count > MAX_PAGES {
        return None;
    }
    let (mut now, mut stock) = (PageList::default(), PageList::default());
    for i in 0..count {
        let page = core.rd(begin + 4 * i as u32);
        now.push(page);
        if !placed.owns(page) {
            stock.push(page);
        }
    }
    let want = pages(kind, &stock, placed);
    (want != now && !want.as_slice().is_empty()).then_some((now, want))
}

#[cfg(test)]
mod tests;
