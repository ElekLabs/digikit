//! `TopPage`: the module page that is on top of the firmware's view stack now (docs/plans/shortcuts.md 8.6a).

/// The page on top: the module that opened it (module record + 1), the hash of its id (the `scope` of the actions that are for it), the address and count of the `dk_chord` list its focused control gave
/// (`dk_ui_view_set_chords`; in the module's memory, which core/ui keeps) and whether it is modal. A fact of one moment: the service asks again at each press that needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TopPage {
    owner: u8,
    scope: u32,
    chords: u32,
    count: u32,
    modal: bool,
}

impl TopPage {
    pub const fn new(owner: u8, scope: u32, chords: u32, count: u32, modal: bool) -> TopPage {
        TopPage {
            owner,
            scope,
            chords,
            count,
            modal,
        }
    }

    pub const fn owner(&self) -> u8 {
        self.owner
    }

    pub const fn scope(&self) -> u32 {
        self.scope
    }

    /// The address of the first `dk_chord` of the focused control's list (0 with none) and how many there are.
    pub const fn chords(&self) -> (u32, u32) {
        (self.chords, self.count)
    }

    /// While the page is on top no page or global shortcut fires.
    pub const fn modal(&self) -> bool {
        self.modal
    }
}
