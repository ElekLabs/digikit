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
//! Each audio host implements `Host` (the DSP link on the Digitakt II and Digitone II, the peer mailbox on the Syntakt); the runtime picks the one of its device and
//! the caller sees `Playhead`, whose methods are the same on every device. A device whose host has no source answers `Err(NoSource)`, and the caller logs it: nothing is guessed.
use core::fmt;

mod refusals;
mod selection;
#[cfg(test)]
mod tests;

pub use refusals::Refusals;
pub use selection::Selection;

/// The tracks a packed word can name.
pub const TRACKS: u32 = 16;
/// The frames a packed word can carry: bits 0 to 26.
pub const FRAME_MAX: u32 = (1 << 27) - 1;
const ACTIVE: u32 = 1 << 31;
const TRACK_SHIFT: u32 = 27;

/// Window 3 word 3 of the DSP link: the track whose playhead the voices publish, plus 1 (0: none), `Selection::wire`. Only the runtime writes it (`Link::set_playhead_track`).
/// It lives here, not in `link.rs`, because `link.rs` is part of the service ABI hash (`SVC_ABI_FILES`) and a service never reads this word.
pub const LINK_WORD: u32 = 3;
// The one guard against a second owner of the word: it must lie past the span channel's control words (`link::STATS_CTL_WORDS`), which `Link::set_stats_ctl` accepts.
const _: () = assert!(LINK_WORD >= crate::link::STATS_CTL_WORDS);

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
    /// The track is not the selected one: no voice publishes for it.
    NotSelected,
}

impl Error {
    /// The `cause` argument of the `PLAYHEAD_REFUSED` log event (sdk/decl/log.toml).
    pub const fn cause(self) -> u32 {
        match self {
            Error::NoSource => 1,
            Error::Track => 2,
            Error::NotSelected => 3,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoSource => f.write_str("the audio host has no playhead source"),
            Error::Track => f.write_str("the track is not one a playhead word names"),
            Error::NotSelected => {
                f.write_str("the track is not the one whose playhead is published")
            }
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

/// One audio host: the two things the owner needs of it. A host with neither answers `Err(NoSource)` to both, so the absence is an answer and never a silent zero.
pub trait Host {
    /// Tell the host which track's playhead the voices publish: the track + 1, 0 for none (`Selection::wire`). The same word again is harmless.
    fn publish(&mut self, wire: u32) -> Result<(), Error>;
    /// The word the voices published in the last block.
    fn raw(&mut self) -> Result<u32, Error>;
}

/// The one owner of the playhead of a device: the selected track and the audio host that carries it.
pub struct Playhead<H: Host> {
    host: H,
    selection: Selection,
    refusals: Refusals,
}

impl<H: Host> Playhead<H> {
    pub const fn new(host: H) -> Self {
        Playhead {
            host,
            selection: Selection::new(),
            refusals: Refusals::new(),
        }
    }

    /// Publish the playhead of `track`. The selection changes only when the host took it, so a failure leaves things as they were; the same track again sends nothing.
    pub fn select(&mut self, track: u32) -> Result<(), Error> {
        let mut next = self.selection;
        if !next.select(track) {
            return if track >= TRACKS {
                Err(Error::Track)
            } else {
                Ok(())
            };
        }
        self.host.publish(next.wire())?;
        self.selection = next;
        self.refusals.reset();
        Ok(())
    }

    /// Whether `error` is the first of its cause since the selection last changed: the caller logs exactly then, so a page that asks at every redraw logs once.
    pub fn first_refusal(&mut self, error: Error) -> bool {
        self.refusals.first(error)
    }

    /// Publish nothing. The same call again sends nothing.
    pub fn clear(&mut self) -> Result<(), Error> {
        let mut next = self.selection;
        if !next.clear() {
            return Ok(());
        }
        self.host.publish(next.wire())?;
        self.selection = next;
        self.refusals.reset();
        Ok(())
    }

    pub fn selected(&self) -> Option<u32> {
        self.selection.selected()
    }

    /// Where the voice of `track` is playing. Only the selected track has an answer: another track is `Err(NotSelected)`, since no voice publishes for it.
    pub fn position(&mut self, track: u32) -> Result<Position, Error> {
        if self.selection.selected() != Some(track) {
            return Err(Error::NotSelected);
        }
        let word = self.host.raw()?;
        unpack(word, track)
    }
}
