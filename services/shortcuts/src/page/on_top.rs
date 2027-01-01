//! `OnTop`: what is on top of the firmware's view stack at one moment, as far as a shortcut asks (docs/plans/shortcuts.md 8.6a). The service reads it in one call
//! (`KeyRoutine::on_top`) and asks again at each press that needs it.
use super::TopPage;

/// All-zero bytes are `Other`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum OnTop {
    /// A view of the firmware that none of the others is, no view, or an image that cannot tell.
    Other,
    /// The firmware's main page: no menu, popup or question of the firmware and no page of a module is over it. A module's overlay does not count.
    Main,
    /// A question of the firmware: it waits for YES or NO.
    Question,
    /// A page of a module.
    Page(TopPage),
}

impl OnTop {
    /// The module page on top, if it is one.
    pub fn page(&self) -> Option<&TopPage> {
        match self {
            OnTop::Page(page) => Some(page),
            _ => None,
        }
    }
}
