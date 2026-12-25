//! What the page did with an input event.

/// The answer of [`ShortcutsPage::input`](crate::shortcuts::ShortcutsPage::input).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageAction {
    /// Not the page's: the view may use it.
    Unhandled,
    /// Taken; nothing on the screen changes.
    Consumed,
    /// The cursor moved.
    Moved,
    /// The page's state or a binding changed: draw again.
    Changed,
    /// NO on the list: close the page.
    Close,
}
