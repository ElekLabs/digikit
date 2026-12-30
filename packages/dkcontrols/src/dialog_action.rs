/// One step a dialog asks of its owner. The order of the steps in a [`DialogAction::Steps`] is the order the owner runs them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogStep {
    /// Close the window.
    Close,
    /// Call back with the confirm answer.
    Confirmed(bool),
    /// Call back with the chosen index.
    Chosen(usize),
}

/// What a [`DialogResult`](crate::DialogResult) did with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogAction {
    /// The highlighted choice changed.
    Moved(usize),
    /// Run these steps, first then second.
    Steps(DialogStep, Option<DialogStep>),
    /// Taken, nothing to do (stock windows return 1 for nearly every key).
    Swallowed,
    /// Not the window's: goes on to the view.
    Unhandled,
}
