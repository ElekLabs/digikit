use crate::{CellAction, DialogAction, ListAction, PanelAction, TextAction, ToggleAction};

/// What the focused component did with an event, by its kind; the module acts on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComponentAction {
    List(ListAction),
    Dialog(DialogAction),
    Text(TextAction),
    Panel(PanelAction),
    Toggle(ToggleAction),
    Cells(CellAction),
    /// A repeat or the release of a press this component took, which its behaviour does not act on: the component keeps the key until its release, and there is nothing for the
    /// module to do.
    Held,
}
