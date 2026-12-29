use crate::{
    CellAction, DialogAction, ListAction, PanelAction, ScrollAction, TextAction, ToggleAction,
};
use crate::{
    CellPage, Chord, ComponentAction, ControlEvent, DialogResult, ListCursor, ScrollView,
    SidePanel, Sources, TextField, TrackToggle,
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
    /// A read-only page taller than the screen.
    Scroll(ScrollView),
}

impl Component {
    /// The chords of this component (what a shortcut scope for it must leave to it).
    pub fn chords(&self) -> &'static [Chord] {
        // if-let chains, not a `match`: a dense match becomes a PC-relative jump table, which is not ColdFire code
        if let Component::List(_) = self {
            ListCursor::CHORDS
        } else if let Component::Dialog(d) = self {
            d.chords()
        } else if let Component::Text(_) = self {
            TextField::<FOCUS_TEXT>::CHORDS
        } else if let Component::Panel(_) = self {
            SidePanel::CHORDS
        } else if let Component::Toggle(_) = self {
            TrackToggle::CHORDS
        } else if let Component::Cells(c) = self {
            c.chords()
        } else if let Component::Scroll(_) = self {
            ScrollView::CHORDS
        } else {
            &[]
        }
    }

    /// Modal: while this component has the focus, no view or global shortcut fires (a confirm or choice window).
    pub fn modal(&self) -> bool {
        matches!(self, Component::Dialog(_))
    }

    /// Apply one event at the block clock reading `now`: `None` when the component does not take it. `texts` are the text fields of the focus.
    pub(crate) fn route(
        &mut self,
        now: u32,
        event: &ControlEvent,
        seed: u32,
        sources: &Sources,
        texts: &mut [Option<TextField<FOCUS_TEXT>>],
    ) -> Option<ComponentAction> {
        // if-let chains, as in `chords`
        if let Component::List(c) = self {
            // the rows are the owner's, read now: the count and the rows that cannot be selected may have changed since the last event. No rows (the owner gave none for this
            // call, as when the event is the release of a key the list took before the focus moved) is no event for the list: its count and selection stay as they were
            let rows = sources.rows()?;
            c.set_count(rows.count());
            taken(
                c.handle_over(now, event, |i| rows.selectable(i)),
                ListAction::Unhandled,
                ComponentAction::List,
            )
        } else if let Component::Dialog(c) = self {
            taken(
                c.handle(event),
                DialogAction::Unhandled,
                ComponentAction::Dialog,
            )
        } else if let Component::Text(slot) = self {
            let field = texts.get_mut(usize::from(slot.0))?.as_mut()?;
            taken(
                field.handle(event, seed),
                TextAction::Unhandled,
                ComponentAction::Text,
            )
        } else if let Component::Panel(c) = self {
            taken(
                c.handle(now, event),
                PanelAction::Unhandled,
                ComponentAction::Panel,
            )
        } else if let Component::Toggle(c) = self {
            taken(
                c.handle(event),
                ToggleAction::Unhandled,
                ComponentAction::Toggle,
            )
        } else if let Component::Cells(c) = self {
            taken(
                c.handle(now, event, sources.cells()),
                CellAction::Unhandled,
                ComponentAction::Cells,
            )
        } else if let Component::Scroll(c) = self {
            taken(
                c.handle(now, event),
                ScrollAction::Unhandled,
                ComponentAction::Scroll,
            )
        } else {
            None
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
