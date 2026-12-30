use crate::{
    CellAction, DialogAction, ListAction, PanelAction, ScrollAction, TextAction, ToggleAction,
};

/// What the focused component did with an event, by its kind; the module acts on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComponentAction {
    List(ListAction),
    Dialog(DialogAction),
    Text(TextAction),
    Panel(PanelAction),
    Toggle(ToggleAction),
    Cells(CellAction),
    Scroll(ScrollAction),
}
