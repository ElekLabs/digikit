//! The peer's receiver as data: what the Syntakt's second CPU answers in the mailbox (`runtime/platform/peer-audio/src/wire.h`), without
//! running its program.
//!
//! [`PeerWireModel`] is the DSP link mode of a peer-CPU device (`dsp: 'link'`): the audio frame clock runs (`MailboxPeer`), and in every frame
//! after the boot handshake the model writes what the real receiver writes in the 512-byte mailbox (`peer/frame.c`): the boot epoch and the version word, the heartbeat,
//! and, for a request MAIN has made, the result and the response. It keeps what those answers depend on (the voice types and the heap
//! accounting of the sample pool) and nothing else: no voice plays, no PCM is stored, the statistics block is zero. A request it cannot answer
//! as the real receiver does is an error that stops the run, never a silent answer.
//!
//! `layout` holds the one Rust definition of the wire (checked against `wire.h` by `header_tests`: a wire change in the runtime fails them), `voice` and `pool` the commands,
//! `record` the recorder of the real receiver's exchanges, which `tests/peer_wire_replay.rs` replays into the model.

mod layout;
mod model;
mod pool;
mod record;
mod renderer;
mod snap;
mod voice;
mod wire_numbers;

pub use layout::{
    Command, Geometry, PeerWireError, REPLY_IN_USE, REPLY_INVALID, REPLY_NO_SPACE, REPLY_OK,
    VERSION, WIRE_WORDS, WireWindow, word,
};
pub use model::PeerWireModel;
pub use record::{Exchange, Recorder};

#[cfg(test)]
mod header_tests;
#[cfg(test)]
mod tests;
