//! The playhead of a track's voice: where in its sample the voice is playing, the same answer on every device (docs/plans/syntakt-pages.md "Waveform page, all devices").
//!
//! One question, "where is the voice of track T playing?", answered as a sample frame, the pool slot the voice plays and an active flag. The frame is the voice's cursor, an index
//! into the sample at the sample's own rate; the slot is the module's own value (for SHOT the entry of the pool the voice latched), which the runtime carries and never reads; active
//! means the voice is sounding now. After the voice ends, is killed or its module unloads, the answer is "not active".
//!
//! A voice publishes one packed word for the track that is selected: bit 31 active, bits 25 to 28 the slot, bits 0 to 24 the frame (`pack`). Bits 29 and 30 are not the voice's: the
//! audio host puts the generation of the selection there (`Selection::generation`) whenever it hands the word out, for every block, whether a voice published or not. The SHARC voices
//! store the word through `sdk/dsp/contract/dk_playhead.inc` and `core/dsp-link` puts it, with the generation, into header word 2 of the DSP reply record while a track is
//! selected (otherwise that word is the stock firmware's, and no reader takes it for an answer); the peer voice host does the
//! same into a word of the mailbox (`core/peer-audio`, wire.h). `unpack` reads a word for the generation that is current and refuses a word of another one (the selection changed a
//! block ago), so a stale word never reads as the position of the new track. Two bits name four generations; the owner never hands out a generation whose word may still be on the
//! link (`Selection::settled`).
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

/// The tracks that can be selected.
pub const TRACKS: u32 = 16;
/// The frames a packed word can carry: bits 0 to 24. A frame that does not fit is clamped to this value, which `unpack` refuses (`Error::Range`): 25 bits are 33.5 million frames,
/// 11.65 minutes at 48 kHz; the Syntakt's sample heap holds 32.5 million, but the Digitone II's pool is larger, so a longer sample is possible there.
pub const FRAME_MAX: u32 = (1 << FRAME_BITS) - 1;
pub const FRAME_BITS: u32 = 25;
/// The slots a packed word can carry: bits 25 to 28. The runtime does not interpret the value; the module that publishes it does.
pub const SLOTS: u32 = 16;
const ACTIVE: u32 = 1 << 31;
const SLOT_SHIFT: u32 = FRAME_BITS;
/// The generation of a selection: two bits, 29 and 30, added by the audio host and by `Selection::wire`.
pub const GENERATIONS: u32 = 4;
const GENERATION_SHIFT: u32 = 29;
/// What `wire` carries below the generation: the track + 1, 5 bits.
pub const WIRE_TRACK_MASK: u32 = 0x1f;

/// Window 3 word 3 of the DSP link: the track whose playhead the voices publish, plus 1 (0: none), with the generation of the selection above it, `Selection::wire`. Only the runtime writes it (`Link::set_playhead_track`).
/// It lives here, not in `link.rs`, because `link.rs` is part of the service ABI hash (`SVC_ABI_FILES`) and a service never reads this word.
pub const LINK_WORD: u32 = 3;
// The one guard against a second owner of the word: it must lie past the span channel's control words (`link::STATS_CTL_WORDS`), which `Link::set_stats_ctl` accepts.
const _: () = assert!(LINK_WORD >= crate::link::STATS_CTL_WORDS);

/// Where a voice is playing: the frame is the cursor in the sample, at the sample's own rate; the slot is the module's value for the sample it plays.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Position {
    pub frame: u32,
    pub slot: u32,
    pub active: bool,
}

impl Position {
    /// The voice is not sounding.
    pub const SILENT: Position = Position {
        frame: 0,
        slot: 0,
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
    /// The voice's cursor is past the last frame a word carries (`FRAME_MAX`): the word cannot say where it is, and a wrong place is not drawn.
    Range,
}

impl Error {
    /// The `cause` argument of the `PLAYHEAD_REFUSED` log event (sdk/decl/log.toml).
    pub const fn cause(self) -> u32 {
        match self {
            Error::NoSource => 1,
            Error::Track => 2,
            Error::NotSelected => 3,
            Error::Range => 4,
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
            Error::Range => f.write_str("the cursor is past the frames a playhead word carries"),
        }
    }
}

/// The word a voice publishes for an active voice that plays `slot` at `frame`; the generation bits are zero (the audio host adds them). A frame past `FRAME_MAX` is clamped, never
/// wrapped; a slot past `SLOTS` has no word (0).
pub fn pack(slot: u32, frame: u32) -> u32 {
    if slot >= SLOTS {
        return 0;
    }
    ACTIVE | (slot << SLOT_SHIFT) | frame.min(FRAME_MAX)
}

/// The word with the generation of the selection in bits 29 and 30: what the audio hosts hand to the ColdFire for every block (the SHARC block tail and the peer voice host do the same).
pub fn stamped(word: u32, generation: u32) -> u32 {
    (word & !(3 << GENERATION_SHIFT)) | ((generation & (GENERATIONS - 1)) << GENERATION_SHIFT)
}

/// The generation a word carries.
pub fn generation_of(word: u32) -> u32 {
    (word >> GENERATION_SHIFT) & (GENERATIONS - 1)
}

/// The position a published `word` says for the selection of `generation`: `Position::SILENT` for a word that is not active and for a word of another generation (the selection
/// changed a block ago), `Err(Range)` for the clamped frame.
pub fn unpack(word: u32, generation: u32) -> Result<Position, Error> {
    if word & ACTIVE == 0 || generation_of(word) != generation & (GENERATIONS - 1) {
        return Ok(Position::SILENT);
    }
    let frame = word & FRAME_MAX;
    if frame == FRAME_MAX {
        return Err(Error::Range);
    }
    Ok(Position {
        frame,
        slot: (word >> SLOT_SHIFT) & (SLOTS - 1),
        active: true,
    })
}

/// One audio host: the two things the owner needs of it. A host with neither answers `Err(NoSource)` to both, so the absence is an answer and never a silent zero.
pub trait Host {
    /// Tell the host which track's playhead the voices publish: the track + 1, 0 for none (`Selection::wire`). The same word again is harmless.
    fn publish(&mut self, wire: u32) -> Result<(), Error>;
    /// The word the voices published in the last block: `None` when the link has no answer (a receiver that is not up, or a selection it has not applied yet), which is not the word 0 of an
    /// answer of generation 0 with no voice sounding. A host answers only once it has applied the last `publish`: before that the word may not be one of ours at all.
    fn raw(&mut self) -> Result<Option<u32>, Error>;
}

/// The one owner of the playhead of a device: the selected track and the audio host that carries it.
///
/// A track that is asked for while every generation may still be on the link (`Selection::can_advance`) waits in `pending`: the owner sends it as soon as a word shows the current
/// generation, so a late word of an earlier selection can never carry the generation of the new one. The page asks again at every redraw and `position` sends it.
pub struct Playhead<H: Host> {
    host: H,
    selection: Selection,
    pending: Option<u32>,
    refusals: Refusals,
}

impl<H: Host> Playhead<H> {
    pub const fn new(host: H) -> Self {
        Playhead {
            host,
            selection: Selection::new(),
            pending: None,
            refusals: Refusals::new(),
        }
    }

    /// Send `track` when the link can tell its words from the earlier ones: `Ok(true)` it was sent, `Ok(false)` it must wait for a word of the current generation. A failure of the host
    /// leaves the selection as it was; the same call again sends.
    fn advance(&mut self, track: u32) -> Result<bool, Error> {
        if !self.selection.can_advance() {
            let answer = self.host.raw()?;
            self.selection.observe(answer);
            if !self.selection.can_advance() {
                return Ok(false);
            }
        }
        let mut next = self.selection;
        next.select(track);
        self.host.publish(next.wire())?;
        self.selection = next;
        self.refusals.reset();
        Ok(true)
    }

    /// Publish the playhead of `track`. The selection changes only when the host took it, so a failure leaves things as they were; the same track again sends nothing. When the link may still
    /// carry a word of every generation, the track waits (`position` sends it) and this is `Ok`.
    pub fn select(&mut self, track: u32) -> Result<(), Error> {
        if track >= TRACKS {
            return Err(Error::Track);
        }
        if self.selection.selected() == Some(track) {
            self.pending = None;
            return Ok(());
        }
        if self.advance(track)? {
            self.pending = None;
        } else {
            self.pending = Some(track);
        }
        Ok(())
    }

    /// Whether `error` is the first of its cause since the selection last changed: the caller logs exactly then, so a page that asks at every redraw logs once.
    pub fn first_refusal(&mut self, error: Error) -> bool {
        self.refusals.first(error)
    }

    /// Publish nothing. The same call again sends nothing.
    pub fn clear(&mut self) -> Result<(), Error> {
        self.pending = None;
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

    /// Where the voice of `track` is playing. Only the selected track has an answer: another track is `Err(NotSelected)`, since no voice publishes for it. A track that waits for the
    /// link is silent until it is sent.
    pub fn position(&mut self, track: u32) -> Result<Position, Error> {
        if let Some(wanted) = self.pending {
            // an error of the host is the page's to see in the read below or at the next ask; the track stays pending
            if let Ok(true) = self.advance(wanted) {
                self.pending = None;
            }
        }
        if self.selection.selected() != Some(track) {
            return if self.pending == Some(track) {
                Ok(Position::SILENT)
            } else {
                Err(Error::NotSelected)
            };
        }
        let answer = self.host.raw()?;
        self.selection.observe(answer);
        match answer {
            Some(word) => unpack(word, self.selection.generation()),
            None => Ok(Position::SILENT),
        }
    }
}
