//! The firmware's copy of each track's words, which its frame builder smooths once a block: the layout of one device (`[machines.mirror]` of its device file).

/// The layout of the rows: one for each track (the Digitone II: for each voice). A row holds `header_words` words and then the words of the sound, by their index.
pub struct MirrorRows {
    /// How many rows, from the first, can hold the sound of one of our machines.
    pub rows: u32,
    pub row_words: u32,
    pub header_words: u32,
    pub types: TrackType,
}

/// Where the frame builder holds the machine type of a track.
pub enum TrackType {
    /// The sounds behind the kit pointer (the Digitakt II, whose rows hold stock types only): the sound that the copy of the track names, else the kit's.
    KitSound,
    /// One byte for each row, `stride` bytes apart, `at` bytes into the array that the hook gives (without one: into the input of the smoother).
    Byte { at: u32, stride: u32 },
}

/// The pointers behind the kit pointer before the first track's sound.
const KIT_SOUNDS: usize = 2;
const KIT_SOUND: usize = 0x34;
const SOUND_STRIDE: usize = 0x450;
const SOUND_TYPE: usize = 0xa2;

impl TrackType {
    /// The machine type of the sound in row `track`, None for a track without a sound. `input` is the smoother's input, `array` what the hook gives for the device (null: nothing).
    ///
    /// # Safety
    /// `array` (or `input`) holds the types as the device's layout says.
    pub unsafe fn of(&self, track: u32, input: *const u8, array: *const u8) -> Option<u8> {
        let track = track as usize;
        match *self {
            TrackType::KitSound => {
                let kit = array.cast::<*const u8>();
                let mut sound = *kit.add(KIT_SOUNDS + track);
                if sound.is_null() {
                    let live = *kit;
                    if live.is_null() {
                        return None;
                    }
                    sound = live.add(KIT_SOUND + SOUND_STRIDE * track);
                }
                Some(*sound.add(SOUND_TYPE))
            }
            TrackType::Byte { at, stride } => {
                let base = if array.is_null() { input } else { array };
                Some(*base.add(at as usize + stride as usize * track))
            }
        }
    }
}

#[cfg(test)]
mod tests;
