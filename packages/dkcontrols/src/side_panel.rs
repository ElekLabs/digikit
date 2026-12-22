use crate::{checked_chords, Chord, Control, ControlEvent, PanelAction, PanelSide};

/// Which part of the view has the keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Active {
    Main,
    Panel(PanelSide),
}

/// The open/close rules of a view with side panels (finding 204, **[V]**). The flags are per instance: a view passes `has_left` and `has_right` to its ctor, and a pick view can
/// have the left panel only. The bank overlay's own LEFT/RIGHT (bank step) is the owner's: it does not send those events here while the overlay is up.
///
/// - LEFT at the main list opens the left panel when the view has one; RIGHT opens the right panel when the view has one (not gated on a checked row).
/// - From a panel the opposite arrow returns to the main list; LEFT in the left panel and RIGHT in the right panel do nothing.
/// - NO (on a tap, as in the lists, finding 202 section 2) steps panel to main, and main to close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidePanel {
    has_left: bool,
    has_right: bool,
    active: Active,
}

impl SidePanel {
    /// The chords this behaviour acts on (the contract of design-system.md section 15; a test walks the key space against it).
    pub const CHORDS: &'static [Chord] = checked_chords(&[
        Chord::new(Control::Left, 0, 0),
        Chord::new(Control::Right, 0, 0),
        Chord::new(Control::No, 0, 0),
    ]);

    pub const fn new(has_left: bool, has_right: bool) -> SidePanel {
        SidePanel {
            has_left,
            has_right,
            active: Active::Main,
        }
    }

    /// The open panel, if one is.
    pub const fn open(&self) -> Option<PanelSide> {
        match self.active {
            Active::Main => None,
            Active::Panel(side) => Some(side),
        }
    }

    /// Back to the main list, whichever panel was open (the owner leaves when its panel has nothing to show or a row was chosen). Safe to repeat.
    pub fn close(&mut self) {
        self.active = Active::Main;
    }

    pub fn handle(&mut self, event: &ControlEvent) -> PanelAction {
        self.handle_with(event, true)
    }

    /// As [`handle`](Self::handle), with the right panel openable only when `right_ready` (the owner has something to show in it); RIGHT is consumed otherwise and nothing opens.
    pub fn handle_with(&mut self, event: &ControlEvent, right_ready: bool) -> PanelAction {
        match (event.control(), self.active) {
            (Control::Left, Active::Main) if event.first_press() => {
                self.enter(PanelSide::Left, self.has_left)
            }
            (Control::Right, Active::Main) if event.first_press() => {
                self.enter(PanelSide::Right, self.has_right && right_ready)
            }
            (Control::Right, Active::Panel(PanelSide::Left)) if event.first_press() => self.leave(),
            (Control::Left, Active::Panel(PanelSide::Right)) if event.first_press() => self.leave(),
            (Control::Left, Active::Panel(PanelSide::Left))
            | (Control::Right, Active::Panel(PanelSide::Right))
                if event.first_press() =>
            {
                PanelAction::Ignored
            }
            (Control::No, Active::Panel(_)) if event.tap() => self.leave(),
            (Control::No, Active::Main) if event.tap() => PanelAction::Close,
            // the repeats and the release of a key taken on its press are consumed with it
            (Control::No | Control::Left | Control::Right, _) => PanelAction::Ignored,
            _ => PanelAction::Unhandled,
        }
    }

    fn enter(&mut self, side: PanelSide, has: bool) -> PanelAction {
        if !has {
            return PanelAction::Ignored;
        }
        self.active = Active::Panel(side);
        PanelAction::Open(side)
    }

    fn leave(&mut self) -> PanelAction {
        self.active = Active::Main;
        PanelAction::BackToMain
    }
}

#[cfg(test)]
mod tests;
