/// What a [`ListCursor`](crate::ListCursor) did with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListAction {
    /// The selection changed (the new selection is `ListCursor::selected`).
    Moved,
    /// YES or the level push on a tap: run row `selected`.
    Picked(usize),
    /// NO on a tap: close the list.
    Back,
    /// LEFT or RIGHT: adjust the selected item by this signed amount (1, or sens / 2 with FUNC).
    Adjusted(i32),
    /// Taken with no change: an end of the list, or an encoder click.
    Consumed,
    /// Not the list's: TRIG keys, page keys and every other key go on to the view.
    Unhandled,
}
