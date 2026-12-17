use crate::{CellAction, DialogAction, ListAction, PanelAction, TextAction, ToggleAction};
use crate::{
    CellPage, Cells, Chord, ComponentAction, ControlEvent, DialogResult, ListCursor, SidePanel,
    TextField, TrackToggle,
};

/// The most characters of a text component.
pub const FOCUS_TEXT: usize = 24;

/// One focusable component of a view: one of the behaviours, owned by the [`Focus`](crate::Focus) it was added to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Component {
    List(ListCursor),
    Dialog(DialogResult),
    Text(TextField<FOCUS_TEXT>),
    Panel(SidePanel),
    Toggle(TrackToggle),
    Cells(CellPage),
}

impl Component {
    /// The chords of this component (what a shortcut scope for it must leave to it).
    pub fn chords(&self) -> &'static [Chord] {
        match self {
            Component::List(_) => ListCursor::CHORDS,
            Component::Dialog(d) => d.chords(),
            Component::Text(_) => TextField::<FOCUS_TEXT>::CHORDS,
            Component::Panel(_) => SidePanel::CHORDS,
            Component::Toggle(_) => TrackToggle::CHORDS,
            Component::Cells(c) => c.chords(),
        }
    }

    /// Apply one event: `None` when the component does not take it.
    pub(crate) fn route(
        &mut self,
        event: &ControlEvent,
        seed: u32,
        cells: &dyn Cells,
    ) -> Option<ComponentAction> {
        match self {
            Component::List(c) => taken(
                c.handle(event),
                ListAction::Unhandled,
                ComponentAction::List,
            ),
            Component::Dialog(c) => taken(
                c.handle(event),
                DialogAction::Unhandled,
                ComponentAction::Dialog,
            ),
            Component::Text(c) => taken(
                c.handle(event, seed),
                TextAction::Unhandled,
                ComponentAction::Text,
            ),
            Component::Panel(c) => taken(
                c.handle(event),
                PanelAction::Unhandled,
                ComponentAction::Panel,
            ),
            Component::Toggle(c) => taken(
                c.handle(event),
                ToggleAction::Unhandled,
                ComponentAction::Toggle,
            ),
            Component::Cells(c) => taken(
                c.handle(event, cells),
                CellAction::Unhandled,
                ComponentAction::Cells,
            ),
        }
    }

    /// `elapsed_ms` passed (time reaches a component only here).
    pub(crate) fn tick(&mut self, elapsed_ms: u32) {
        if let Component::Cells(c) = self {
            c.tick(elapsed_ms);
        }
    }
}

fn taken<A: PartialEq>(
    action: A,
    unhandled: A,
    wrap: impl FnOnce(A) -> ComponentAction,
) -> Option<ComponentAction> {
    (action != unhandled).then(|| wrap(action))
}
