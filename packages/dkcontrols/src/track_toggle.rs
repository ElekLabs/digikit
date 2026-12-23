use crate::{checked_chords, Chord, Control, ControlEvent, ToggleAction};

/// The TRIG keys of a page: the cells of the track toggle grid it shows (finding 211).
pub const CELLS_PER_PAGE: usize = 16;

/// The keys of a track toggle grid screen (finding 211 **[D]**: CONTROL ALL CONFIG and COMPRESSOR ROUTING): a TRIG key switches the cell of its page, UP and DOWN change the page.
/// Owns the page. The cells' on and off state is the caller's (stock keeps it in the project); this only says which cell a key switches.
///
/// - A TRIG key on a first press (down, not a repeat; FUNC is not looked at) is `Toggle(page * 16 + key)`. Its repeats and its release are consumed with it.
/// - UP is the previous page and DOWN the next, on any down (a repeat included); the page clamps at 0 and at the last page, and the clamped press is `Consumed`.
/// - Every other key is `Unhandled`: YES and NO close the screen and are its owner's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackToggle {
    page: usize,
    pages: usize,
}

impl TrackToggle {
    /// The chords this behaviour acts on (the contract of design-system.md section 15; a test walks the key space against it).
    pub const CHORDS: &'static [Chord] = checked_chords(&[
        Chord::group(Control::Trig(0), 0, 0),
        Chord::new(Control::Up, 0, 0),
        Chord::new(Control::Down, 0, 0),
    ]);

    /// A screen of `pages` pages (at least 1) on page 0.
    pub const fn new(pages: usize) -> TrackToggle {
        TrackToggle {
            page: 0,
            pages: if pages == 0 { 1 } else { pages },
        }
    }

    /// The page shown, 0 for the first.
    pub const fn page(&self) -> usize {
        self.page
    }

    pub const fn pages(&self) -> usize {
        self.pages
    }

    pub fn handle(&mut self, event: &ControlEvent) -> ToggleAction {
        match event.control() {
            Control::Trig(key) if event.first_press() => {
                ToggleAction::Toggle(self.page * CELLS_PER_PAGE + usize::from(key))
            }
            // the repeats and the release of a TRIG key are consumed with its press
            Control::Trig(_) => ToggleAction::Consumed,
            Control::Up if event.down() => self.go_to(self.page.checked_sub(1)),
            Control::Down if event.down() => self.go_to(Some(self.page + 1)),
            Control::Up | Control::Down => ToggleAction::Consumed,
            _ => ToggleAction::Unhandled,
        }
    }

    fn go_to(&mut self, page: Option<usize>) -> ToggleAction {
        match page {
            Some(p) if p < self.pages => {
                self.page = p;
                ToggleAction::PageChanged
            }
            _ => ToggleAction::Consumed,
        }
    }
}

#[cfg(test)]
mod tests;
