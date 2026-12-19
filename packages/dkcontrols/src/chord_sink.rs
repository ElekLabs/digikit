use crate::Chord;

/// Where a [`Focus`](crate::Focus) pushes the chords of its focused component: the effect the C `dk_focus` implements with `dk_ui_view_set_chords(view, ...)`, so the view pool
/// keeps the current list of its view and decides a press without asking back. Host tests pass a fake and check every push.
pub trait ChordSink {
    /// The focused component's chords (empty with nothing focused), static for the package's lifetime; `modal`: while this component has the focus no view or global shortcut fires.
    fn set_chords(&mut self, chords: &'static [Chord], modal: bool);
}
