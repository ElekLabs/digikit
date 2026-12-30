/// What a [`TextField`](crate::TextField) did with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAction {
    /// The text or the cursor changed.
    Edited,
    /// YES: the text is trimmed; call `done(text)` when `call_done`, then close.
    Finished { call_done: bool },
    /// NO: close without a callback.
    Cancelled,
    /// FUNC went down: open the character picker (its UI comes later).
    OpenPicker,
    /// Taken, no change.
    Ignored,
    /// Not the field's.
    Unhandled,
}
