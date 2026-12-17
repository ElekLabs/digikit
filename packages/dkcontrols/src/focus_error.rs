/// Why a [`Focus`](crate::Focus) verb refused. A refusal leaves the focus as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusError {
    /// All `FOCUS_CAPACITY` places are taken.
    Full,
    /// No such component (the focus is empty, or the id is not one of its).
    NoComponent,
    /// The text field of a text component is already used by another component.
    TextInUse,
    /// Cell `index` of the cells given to [`Focus::add_cells`](crate::Focus::add_cells) has a range smaller than one step of its feel's unit: its first detent would jump to the end.
    BadCell(usize),
}
