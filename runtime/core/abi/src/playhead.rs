//! The playhead of a track's voice: where in its sample the voice is playing, the same answer on every device (docs/plans/syntakt-pages.md "Waveform page, all devices").
//!
//! One question, "where is the voice of track T playing?", answered as a sample frame and an active flag. The frame is the voice's cursor, an index into the sample at the
//! sample's own rate; active means the voice is sounding that sample now. After the voice ends, is killed or its module unloads, the answer is "not active".
//!
//! A voice publishes one packed word for the track that is selected: bit 31 active, bits 27 to 30 the track, bits 0 to 26 the frame (`pack`). The SHARC voices store it through
//! `sdk/dsp/contract/dk_playhead.inc` and `core/dsp-link` puts it into header word 2 of the DSP reply record; the peer voice host puts it into a word of the mailbox
//! (`core/peer-audio`, wire.h). A word is 0 when no voice published in that block. `unpack` reads a word for the track that is asked about and refuses a word that belongs to
//! another track (the selection changed a block ago), so a stale word never reads as the position of the new track.
//!
//! Each audio host owns one `PositionSource` (the DSP link on the Digitakt II and Digitone II, the peer mailbox on the Syntakt); the runtime picks the one of its device and
//! the caller sees one signature. A device whose host has no source answers `Err(NoSource)`, and the caller logs it: nothing is guessed.
use core::fmt;

mod selection;
#[cfg(test)]
mod tests;

pub use selection::Selection;

/// The tracks a packed word can name.
pub const TRACKS: u32 = 16;
/// The frames a packed word can carry: bits 0 to 26.
pub const FRAME_MAX: u32 = (1 << 27) - 1;
const ACTIVE: u32 = 1 << 31;
const TRACK_SHIFT: u32 = 27;

/// Where a voice is playing: the frame is the cursor in the sample, at the sample's own rate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Position {
    pub frame: u32,
    pub active: bool,
}

impl Position {
    /// The voice is not sounding.
    pub const SILENT: Position = Position {
        frame: 0,
        active: false,
    };
}

/// Why a position could not be read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Error {
    /// The audio host of this device has no position source (the caller logs it).
    NoSource,
    /// The track is past the tracks a packed word names.
    Track,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoSource => f.write_str("the audio host has no playhead source"),
            Error::Track => f.write_str("the track is not one a playhead word names"),
        }
    }
}

/// The word a voice publishes for an active voice of `track` at `frame`. A frame past `FRAME_MAX` is clamped; a track past `TRACKS` has no word (0).
pub fn pack(track: u32, frame: u32) -> u32 {
    if track >= TRACKS {
        return 0;
    }
    ACTIVE | (track << TRACK_SHIFT) | frame.min(FRAME_MAX)
}

/// The position a published `word` says for `track`: `Position::SILENT` for the word 0 (nothing published in the block) and for a word of another track.
pub fn unpack(word: u32, track: u32) -> Result<Position, Error> {
    if track >= TRACKS {
        return Err(Error::Track);
    }
    if word & ACTIVE == 0 || (word >> TRACK_SHIFT) & (TRACKS - 1) != track {
        return Ok(Position::SILENT);
    }
    Ok(Position {
        frame: word & FRAME_MAX,
        active: true,
    })
}

/// One audio host's position source. `raw` is the word the host last published for the track it was told to publish (`Selection`); `read` unpacks it for `track`.
pub trait PositionSource {
    /// The packed word of the last block, or `Err(NoSource)` when the host cannot give one.
    fn raw(&mut self) -> Result<u32, Error>;

    /// The position of the voice of `track`.
    fn read(&mut self, track: u32) -> Result<Position, Error> {
        let word = self.raw()?;
        unpack(word, track)
    }
}
