use crate::PanelSide;

/// What a [`SidePanel`](crate::SidePanel) did with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    /// Open this panel.
    Open(PanelSide),
    /// A panel closed: back to the main list.
    BackToMain,
    /// NO at the main list: close the view.
    Close,
    /// Taken, no change (LEFT in the left panel, an arrow the view has no panel for).
    Ignored,
    /// Not the panel's; the active list or panel handles it.
    Unhandled,
}
