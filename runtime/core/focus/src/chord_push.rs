use crate::Host;
use dkcontrols::{Chord, ChordSink};

/// Where the chords of the focused component go: the view pool of core/ui, through [`Host::set_view_chords`]. Built for the length of one call from the view the state keeps; owns nothing.
///
/// A refused push (the view is not open) is logged as `dk_focus chords` with the status and changes nothing else: the focus stands, and the pool keeps the list it had, which only lets a shortcut win
/// where the component would have. Pushing the same list twice is the same as once.
pub(crate) struct ChordPush<'a, H: Host> {
    host: &'a H,
    view: *mut u8,
}

impl<'a, H: Host> ChordPush<'a, H> {
    pub(crate) fn new(host: &'a H, view: *mut u8) -> ChordPush<'a, H> {
        ChordPush { host, view }
    }
}

impl<H: Host> ChordSink for ChordPush<'_, H> {
    fn set_chords(&mut self, chords: &'static [Chord], modal: bool) {
        // an empty list is the null pointer with a count of 0, as the header of core/ui says
        let at = if chords.is_empty() {
            core::ptr::null()
        } else {
            chords.as_ptr().cast::<u8>()
        };
        let status = self
            .host
            .set_view_chords(self.view, at, chords.len() as u32, modal);
        if status != 0 {
            self.host.refused("dk_focus chords", status as u32);
        }
    }
}
