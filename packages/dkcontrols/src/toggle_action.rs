/// What a [`TrackToggle`](crate::TrackToggle) did with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToggleAction {
    /// A TRIG key: switch cell `n`, counted over all pages (`TrackToggle::page() * CELLS_PER_PAGE` plus the key).
    Toggle(usize),
    /// UP or DOWN moved to another page (the new page is `TrackToggle::page`).
    PageChanged,
    /// UP or DOWN at the first or last page: taken, nothing changed.
    Consumed,
    /// Not the screen's: every other key goes on to the view.
    Unhandled,
}
