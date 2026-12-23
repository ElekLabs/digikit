//! The chords a view's focused component acts on, as `dk_chord` of `<dk/platform/ui.h>`: kept by pointer, because the lists are static for the life of the module.

use dkrt_sdk::{E_CONTRACT, MAX_CHORDS};

/// The most chords one list may have: a list names what one component acts on, and the shortcuts service reads it for each press, so a count far above a real list is a wrong call.
const MAX: u32 = MAX_CHORDS as u32;

/// The list of a view and whether the view is modal. All zero is the empty list: the focused component acts on no chord, and the view is not modal.
#[derive(Clone, Copy)]
pub(crate) struct ChordList {
    chords: *const u8,
    count: u32,
    modal: bool,
}

impl ChordList {
    pub(crate) const EMPTY: ChordList = ChordList {
        chords: core::ptr::null(),
        count: 0,
        modal: false,
    };

    /// The list a module gave: `count` chords at `chords` (a null pointer is the empty list only with a count of 0). A pointer that is not even, and a count above what one component has, are refused (`E_CONTRACT`).
    pub(crate) fn read(chords: *const u8, count: u32, modal: u32) -> Result<ChordList, i32> {
        let bad = (chords.is_null() && count != 0) || count > MAX || (chords as usize) & 1 != 0;
        if bad {
            return Err(E_CONTRACT);
        }
        Ok(ChordList {
            chords,
            count,
            modal: modal != 0,
        })
    }

    pub(crate) const fn chords(&self) -> *const u8 {
        self.chords
    }

    pub(crate) const fn count(&self) -> u32 {
        self.count
    }

    pub(crate) const fn modal(&self) -> bool {
        self.modal
    }
}
