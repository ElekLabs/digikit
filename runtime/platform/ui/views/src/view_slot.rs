//! One slot of the pool: the state of one module view.

use crate::chord_list::ChordList;
use crate::view_desc::ViewDesc;
use core::cell::Cell;

/// The life of a slot: FREE, then OPENING (a key callback opened it: the push waits for the key release), OPEN (the firmware view is on the stack), CLOSING (a close was asked, the firmware has not removed the view yet), then FREE.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SlotState {
    Free,
    Opening,
    Open,
    Closing,
}

/// The state of one view. The cells are private and the verbs are their only writers; every verb is `&self`, because a callback of a module or of the firmware may re-enter the pool while the pool
/// holds a slot.
pub(crate) struct ViewSlot {
    state: Cell<SlotState>,
    /// Changes at each open of this slot; part of the handle.
    count: Cell<u16>,
    owner: Cell<usize>,
    /// The firmware view, opaque.
    fw_view: Cell<u32>,
    /// A copy of the module's desc.
    desc: Cell<ViewDesc>,
    /// The clock reading of the last run of the page's `tick`, or of the first poll after the view opened; none before that.
    tick_last: Cell<Option<u32>>,
    /// The chords the view's focused component acts on; a closed slot forgets them.
    chords: Cell<ChordList>,
}

impl ViewSlot {
    pub(crate) const fn new() -> Self {
        Self {
            state: Cell::new(SlotState::Free),
            count: Cell::new(0),
            owner: Cell::new(0),
            fw_view: Cell::new(0),
            desc: Cell::new(ViewDesc::EMPTY),
            tick_last: Cell::new(None),
            chords: Cell::new(ChordList::EMPTY),
        }
    }

    /// The state of a slot that was never used.
    pub(crate) fn reset(&self) {
        self.state.set(SlotState::Free);
        self.count.set(0);
        self.owner.set(0);
        self.fw_view.set(0);
        self.clear_desc();
    }

    pub(crate) fn state(&self) -> SlotState {
        self.state.get()
    }

    pub(crate) fn is_free(&self) -> bool {
        self.state.get() == SlotState::Free
    }

    pub(crate) fn count(&self) -> u16 {
        self.count.get()
    }

    pub(crate) fn owner(&self) -> usize {
        self.owner.get()
    }

    pub(crate) fn fw_view(&self) -> u32 {
        self.fw_view.get()
    }

    /// A copy of the desc: hold it over a call, never a reference into the slot.
    pub(crate) fn desc(&self) -> ViewDesc {
        self.desc.get()
    }

    pub(crate) fn is_overlay(&self) -> bool {
        self.desc.get().is_overlay()
    }

    pub(crate) fn flags(&self) -> u32 {
        self.desc.get().flags()
    }

    /// Whether a key can reach the module: the desc has an `input`.
    pub(crate) fn is_callable(&self) -> bool {
        self.desc.get().has_input()
    }

    pub(crate) fn chords(&self) -> ChordList {
        self.chords.get()
    }

    pub(crate) fn set_chords(&self, chords: ChordList) {
        self.chords.set(chords);
    }

    pub(crate) fn tick_last(&self) -> Option<u32> {
        self.tick_last.get()
    }

    pub(crate) fn set_tick_last(&self, now: u32) {
        self.tick_last.set(Some(now));
    }

    /// The slot is taken for `owner` with a copy of `desc`: OPENING, a new count (1 after the count wraps), the timer not started.
    pub(crate) fn take(&self, owner: usize, desc: ViewDesc) {
        self.state.set(SlotState::Opening);
        let next = self.count.get().wrapping_add(1);
        self.count.set(if next == 0 { 1 } else { next });
        self.owner.set(owner);
        self.desc.set(desc);
        self.tick_last.set(None);
        self.chords.set(ChordList::EMPTY);
    }

    pub(crate) fn set_state(&self, state: SlotState) {
        self.state.set(state);
    }

    pub(crate) fn set_fw_view(&self, view: u32) {
        self.fw_view.set(view);
    }

    /// Nothing of the desc is called any more; the flags stay.
    pub(crate) fn drop_callbacks(&self) {
        self.desc.set(self.desc.get().without_callbacks());
        self.chords.set(ChordList::EMPTY);
    }

    /// The slot is free again after a push that did not happen or did not succeed: the owner stays as it was.
    pub(crate) fn release_unpushed(&self) {
        self.state.set(SlotState::Free);
        self.clear_desc();
    }

    /// The slot is free again before its push: nothing of it is on the stack.
    pub(crate) fn abandon(&self) {
        self.state.set(SlotState::Free);
        self.owner.set(0);
        self.clear_desc();
    }

    /// The firmware view is gone: the slot is free.
    pub(crate) fn release(&self) {
        self.state.set(SlotState::Free);
        self.fw_view.set(0);
        self.owner.set(0);
        self.clear_desc();
    }

    fn clear_desc(&self) {
        self.desc.set(ViewDesc::EMPTY);
        self.tick_last.set(None);
        self.chords.set(ChordList::EMPTY);
    }
}

impl Default for ViewSlot {
    fn default() -> Self {
        Self::new()
    }
}
