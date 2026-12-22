//! What the browser did with an input event.

/// The answer of [`Browser::input`](crate::Browser::input).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserAction {
    /// Taken, nothing the view must act on (an end of the list, a key of a panel or a held key).
    Consumed,
    /// The cursor moved to another row.
    Moved,
    /// YES released on a row of the list: run row `n`.
    Picked(usize),
    /// NO released at the list: close the view.
    Back,
    /// A panel choice changed the sort or the filter: the rows are another set or order.
    Changed,
    /// Not the browser's: the key goes on to the stack below.
    Unhandled,
}
