use crate::{CellAction, DialogAction, ListAction, PanelAction, TextAction, ToggleAction};
use crate::{
    CellPage, Cells, Chord, ComponentAction, ControlEvent, DialogResult, ListCursor, SidePanel,
    TextField, TrackToggle,
};

/// The most characters of a text component.
pub const FOCUS_TEXT: usize = 24;

/// The place of a text component's field among the texts of its [`Focus`](crate::Focus). The field is not in the component, so the slot of every component stays small; only
/// [`Focus::add_text`](crate::Focus::add_text) makes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextSlot(pub(crate) u8);

/// One focusable component of a view: one of the behaviours, owned by the [`Focus`](crate::Focus) it was added to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Component {
    List(ListCursor),
    Dialog(DialogResult),
    /// A text field, kept by its focus ([`Focus::text`](crate::Focus::text)).
    Text(TextSlot),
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

    /// Modal: while this component has the focus, no view or global shortcut fires (a confirm or choice window).
    pub fn modal(&self) -> bool {
        matches!(self, Component::Dialog(_))
    }

    /// Apply one event: `None` when the component does not take it. `texts` are the text fields of the focus.
    pub(crate) fn route(
        &mut self,
        event: &ControlEvent,
        seed: u32,
        cells: &dyn Cells,
        texts: &mut [Option<TextField<FOCUS_TEXT>>],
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
            Component::Text(slot) => {
                let field = texts.get_mut(usize::from(slot.0))?.as_mut()?;
                taken(
                    field.handle(event, seed),
                    TextAction::Unhandled,
                    ComponentAction::Text,
                )
            }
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

#[cfg(test)]
mod tests;
