//! Which machine the machine page shows: the machine type of its selected sound, as the two kinds of firmware give it. One kind has a function for it ([`Asked`]); the other
//! has a hooked type reader, and the page reads the selected sound with it ([`Read`]). Each way takes only the firmware calls its own firmware has, passed in by the caller;
//! the caller also picks the way. Both answer with a [`TrackMachine`], so a barred track is judged in one place.
use crate::native_page::track_machine::TrackMachine;
use dkrt_abi::core_api::CoreApi;

/// The machine of the page, on the device `core` runs on.
pub trait MachineTypeFacet {
    fn machine<C: CoreApi>(&self, core: &C) -> TrackMachine;
}

/// The firmware calls of a page whose firmware answers itself.
pub trait AskedPage {
    /// The type of the selected sound, -1 without one.
    fn selected_type(&self) -> i32;
    /// The track of the page.
    fn track(&self) -> u32;
}

/// The firmware calls of a page whose sound is read with the type reader.
pub trait ReadPage {
    /// The selected sound's index: below [`BROWSER_SOUNDS`] a sound of the browser, else the track's sound is the selected one.
    fn sound_index(&self) -> u32;
    /// The type of the browser's sound `index`.
    fn browser_type(&self, index: u32) -> i32;
    /// The track of the page.
    fn track(&self) -> u32;
    /// The type of the sound of `track`.
    fn track_type(&self, track: u32) -> i32;
}

/// The indices of the browser's sounds are below this.
pub const BROWSER_SOUNDS: u32 = 0x80;

/// The firmware is asked for the type; it is judged by the page's track.
pub struct Asked<P>(pub P);

impl<P: AskedPage> MachineTypeFacet for Asked<P> {
    fn machine<C: CoreApi>(&self, core: &C) -> TrackMachine {
        let ty = self.0.selected_type();
        TrackMachine::of(core, self.0.track(), ty)
    }
}

/// The selected sound is read. A sound of the browser has no track and its type is taken as it is; a track's sound is judged by its track.
pub struct Read<P>(pub P);

impl<P: ReadPage> MachineTypeFacet for Read<P> {
    fn machine<C: CoreApi>(&self, core: &C) -> TrackMachine {
        let index = self.0.sound_index();
        if index < BROWSER_SOUNDS {
            return TrackMachine::Usable(self.0.browser_type(index));
        }
        let track = self.0.track();
        TrackMachine::of(core, track, self.0.track_type(track))
    }
}

#[cfg(test)]
mod tests;
