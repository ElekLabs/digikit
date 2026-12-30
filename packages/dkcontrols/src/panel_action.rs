/// What a [`SidePanel`](crate::SidePanel) did with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    /// The cursor moved to another row of the panel.
    Moved,
    /// YES or the level push on this row.
    Picked(usize),
    /// The panel asks to close: the arrow that points back to the main list, or NO. The owner moves the focus back (or shows an earlier page of the panel first).
    Leave,
    /// Taken, no change: an end of the rows, the arrow that points away from the list, the repeat or release of a key it took.
    Consumed,
    /// Not the panel's.
    Unhandled,
}
