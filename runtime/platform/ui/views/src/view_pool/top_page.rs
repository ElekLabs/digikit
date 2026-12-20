//! `top_page`: which module page is on top, for the shortcuts service (`ui_scope_info`).

use super::ViewPool;
use crate::slot_index::SlotIndex;
use crate::top_page::TopPage;
use crate::view_slot::SlotState;

impl ViewPool {
    /// The module page on top of the firmware's view stack: the open, callable, full-screen view whose firmware view is the top of the stack, with the chords its focused component gave and whether it is modal.
    /// `None` while the view is opening or closing, after its module's callbacks were dropped, when a stock view or an overlay covers it, and when the stack cannot be read.
    pub fn top_page(&self) -> Option<TopPage> {
        let (fw, _) = self.link()?;
        let top = fw.top_view();
        if top == 0 {
            return None;
        }
        SlotIndex::ALL.into_iter().find_map(|slot| {
            let view = self.slot(slot);
            let page = view.state() == SlotState::Open
                && view.is_callable()
                && !view.is_overlay()
                && view.fw_view() == top;
            page.then(|| {
                let list = view.chords();
                TopPage::of(
                    view.owner(),
                    view.desc().id_hash(),
                    list.chords(),
                    list.count(),
                    list.modal(),
                )
            })
        })
    }
}
