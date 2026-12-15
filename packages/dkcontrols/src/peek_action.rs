/// What a [`PagePeek`](crate::PagePeek) did with a page-key event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeekAction {
    /// A tap: go to the next page (the owner wraps the index).
    NextPage,
    /// The first auto-repeat: show the peek (all values).
    PeekStart,
    /// The release after a peek: end the peek and do not change the page.
    PeekEnd,
    /// Nothing for the page.
    None,
}
