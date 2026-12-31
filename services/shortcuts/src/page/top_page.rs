//! `TopPage`: what is on top of the firmware's view stack now, as far as a shortcut asks (docs/plans/shortcuts.md 8.6a): a module's page, or a question of the
//! firmware.

use dkrt_sdk::module_owner::ModuleOwner;

/// The page on top: the module that opened it (`ModuleOwner`: module record + 1), the hash of its id (the `scope` of the actions that are for it), the address and count of the `dk_chord` list its focused control gave
/// (`dk_ui_view_set_chords`; in the module's memory, which core/ui keeps) and whether it is modal. A fact of one moment: the service asks again at each press that needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TopPage {
    owner: u8,
    scope: u32,
    chords: u32,
    count: u32,
    modal: bool,
    question: bool,
}

impl TopPage {
    /// No page: owner 0, which is no module's. What a chord keeps when nothing was on top.
    pub(crate) const VACANT: TopPage = TopPage {
        owner: 0,
        scope: 0,
        chords: 0,
        count: 0,
        modal: false,
        question: false,
    };

    /// A question of the firmware is on top: it waits for YES or NO.
    pub const QUESTION: TopPage = TopPage {
        question: true,
        ..TopPage::VACANT
    };

    pub const fn new(
        owner: ModuleOwner,
        scope: u32,
        chords: u32,
        count: u32,
        modal: bool,
    ) -> TopPage {
        TopPage {
            owner: owner.id(),
            scope,
            chords,
            count,
            modal,
            question: false,
        }
    }

    /// The page as core/ui writes it (`ui_top_page`, words of pointer size: owner key, id hash, chords, chord count, modal): `None` when the owner key is no module (it is never cut to a byte).
    pub fn from_words(w: [u32; 5]) -> Option<TopPage> {
        let owner = ModuleOwner::from_key(w[0] as usize)?;
        Some(TopPage::new(owner, w[1], w[2], w[3], w[4] != 0))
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

    /// Whether this is a question of the firmware.
    pub const fn question(&self) -> bool {
        self.question
    }

    /// While the page is on top no page or global shortcut fires.
    pub const fn modal(&self) -> bool {
        self.modal
    }
}
