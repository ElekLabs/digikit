use crate::{checked_chords, Chord, Control, ControlEvent, EventFlags, PeekAction};

/// A page key's tap-cycles and hold-peeks behaviour (finding 202 section 5, **[V]** in outline). The page group test of the stock handler is **[O]**; the caller passes
/// whether the event is the key of the page being shown (`own`).
///
/// - A first press of this page's own key arms the cycle; a first press of any other page key disarms it.
/// - Stock sets the peek flag on any down with the repeat bit (finding 202 section 5), with no own-key test; only the last pressed key repeats, so the owner passes this
///   handler the page keys' events only and the repeat is the armed key's.
/// - The first repeat record (200 ms, `FIRST_REPEAT_TICKS` = 24 key ticks; not the hold flag at 533 ms) starts the peek.
/// - The next release while peeking ends it and is swallowed.
/// - A tap release of the own key, not a repeat, no peek, armed: next page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PagePeek {
    armed: bool,
    peeking: bool,
}

impl PagePeek {
    /// The chords this behaviour acts on (the contract of design-system.md section 15; a test walks the key space against it).
    /// The first repeat starts the peek and the tap of an armed key cycles; the release that ends a peek is the peek's own and is not listed. The owner feeds page keys only.
    pub const CHORDS: &'static [Chord] = checked_chords(&[
        Chord::group(Control::Page(0), EventFlags::DOWN | EventFlags::REPEAT, 0),
        Chord::group(Control::Page(0), EventFlags::TAP, 0),
    ]);

    pub const fn new() -> PagePeek {
        PagePeek {
            armed: false,
            peeking: false,
        }
    }

    pub const fn peeking(&self) -> bool {
        self.peeking
    }

    pub const fn armed(&self) -> bool {
        self.armed
    }

    pub fn handle(&mut self, own: bool, event: &ControlEvent) -> PeekAction {
        let flags = event.flags();
        if flags.down() {
            if flags.repeat() {
                if self.peeking {
                    return PeekAction::None;
                }
                self.peeking = true;
                return PeekAction::PeekStart;
            }
            self.armed = own;
            return PeekAction::None;
        }
        if self.peeking {
            self.peeking = false;
            self.armed = false;
            return PeekAction::PeekEnd;
        }
        if flags.tap() && own && self.armed {
            self.armed = false;
            return PeekAction::NextPage;
        }
        PeekAction::None
    }
}

#[cfg(test)]
mod tests;
