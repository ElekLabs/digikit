/// What a [`ScrollView`](crate::ScrollView) did with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollAction {
    /// The page moved (the new first row is `ScrollView::top`).
    Moved,
    /// NO on a tap: close the page.
    Back,
    /// Taken with no change: an end of the content, the repeat or release of a key, or content that fits.
    Consumed,
    /// Not the scroll view's: every other key goes on to the view.
    Unhandled,
}
