use crate::{Chord, Control, ControlEvent, EventFlags, PanelAction, PanelSide};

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
    pub const CHORDS: &'static [Chord] = &[
        Chord::new(Control::Left, EventFlags::DOWN, EventFlags::REPEAT),
        Chord::new(Control::Right, EventFlags::DOWN, EventFlags::REPEAT),
        Chord::new(Control::No, EventFlags::DOWN, 0),
        Chord::new(Control::No, EventFlags::TAP, 0),
    ];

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

    pub fn handle(&mut self, event: &ControlEvent) -> PanelAction {
        match (event.control(), self.active) {
            (Control::Left, Active::Main) if event.first_press() => {
                self.enter(PanelSide::Left, self.has_left)
            }
            (Control::Right, Active::Main) if event.first_press() => {
                self.enter(PanelSide::Right, self.has_right)
            }
            (Control::Right, Active::Panel(PanelSide::Left)) if event.first_press() => self.leave(),
            (Control::Left, Active::Panel(PanelSide::Right)) if event.first_press() => self.leave(),
            (Control::Left, Active::Panel(PanelSide::Left))
            | (Control::Right, Active::Panel(PanelSide::Right))
                if event.first_press() =>
            {
                PanelAction::Ignored
            }
            (Control::No, _) if event.down() => PanelAction::Ignored,
            (Control::No, Active::Panel(_)) if event.tap() => self.leave(),
            (Control::No, Active::Main) if event.tap() => PanelAction::Close,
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
