use crate::{Chord, Control, ControlEvent, ListAction, ListCursor, PanelAction, PanelSide};

/// One side panel of a list (finding 204, **[V]**): the rows beside the main list and the cursor on them. It is a component of its own: the owner of the screen gives it the focus when the main
/// list reports LEFT or RIGHT (the list's `Adjusted`), and takes it back when the panel reports [`Leave`](PanelAction::Leave). Which panel is open is which component has the focus, so there is no
/// second state for it. The panel's rows are the owner's text: it says how many there are ([`show`](Self::show)) and the draw says how many fit ([`set_visible`](Self::set_visible)). Until the first draw
/// the window is the stock one (the list cursor's [`STOCK_VISIBLE`](crate::ListCursor::STOCK_VISIBLE) rows): a screen draws before it takes input.
///
/// - The arrow that points back to the main list (RIGHT in a left panel, LEFT in a right one) and NO on a tap leave; the other arrow does nothing.
/// - UP, DOWN, the level encoder, YES and the level push are the list's: the cursor of the rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidePanel {
    side: PanelSide,
    cursor: ListCursor,
}

impl SidePanel {
    /// The chords this behaviour acts on (design-system.md section 15; a test walks the key space against it): the keys of its row cursor, the two arrows and NO among them.
    pub const CHORDS: &'static [Chord] = ListCursor::CHORDS;

    /// The rows a side panel holds until a draw reports the real number: the stock pitch over the screen.
    pub const STOCK_VISIBLE: usize = 8;

    /// A closed, empty panel on `side`.
    pub fn new(side: PanelSide) -> SidePanel {
        let mut cursor = ListCursor::stock();
        cursor.set_visible(Self::STOCK_VISIBLE);
        SidePanel { side, cursor }
    }

    pub const fn side(&self) -> PanelSide {
        self.side
    }

    /// The panel shows `count` rows with the cursor on `row` (clamped). Safe to repeat.
    pub fn show(&mut self, count: usize, row: usize) {
        self.cursor.set_count(count);
        self.cursor.select(row);
    }

    pub const fn count(&self) -> usize {
        self.cursor.count()
    }

    pub const fn selected(&self) -> usize {
        self.cursor.selected()
    }

    /// The first row in the window.
    pub const fn top(&self) -> usize {
        self.cursor.top()
    }

    /// The rows the box holds now: the draw reports it.
    pub fn set_visible(&mut self, rows: usize) {
        self.cursor.set_visible(rows);
    }

    pub fn handle(&mut self, now: u32, event: &ControlEvent) -> PanelAction {
        let control = event.control();
        let back = if self.side == PanelSide::Left {
            Control::Right
        } else {
            Control::Left
        };
        if control == back && event.first_press() || control == Control::No && event.tap() {
            return PanelAction::Leave;
        }
        let action = self.cursor.handle(now, event);
        if action == ListAction::Unhandled {
            PanelAction::Unhandled
        } else if action == ListAction::Moved {
            PanelAction::Moved
        } else if let ListAction::Picked(row) = action {
            PanelAction::Picked(row)
        } else {
            PanelAction::Consumed
        }
    }
}

#[cfg(test)]
mod tests;
