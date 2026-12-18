//! The wire of `wire.h` (version 9) as Rust: word indices of the 512-byte mailbox, command numbers, replies, and the device's geometry.

use std::fmt;

/// `PEER_AUDIO_V9`: the version word the receiver writes at boot.
pub const VERSION: u32 = 0x4450_4109;
/// The boot epoch the model reports (the real one is the peer's boot generation; MAIN only needs it non-zero and stable).
pub const BOOT_EPOCH: u32 = 1;
/// `PEER_AUDIO_CHUNK_FRAMES`.
pub const CHUNK_FRAMES: u32 = 224;
/// `PEER_AUDIO_VOICE_RANGES`.
pub const VOICE_RANGES: usize = 8;
/// Words of the mailbox (`sizeof(PeerAudioWire) == 512`).
pub const WIRE_WORDS: usize = 128;

pub const REPLY_OK: i32 = 0;
pub const REPLY_INVALID: i32 = -1;
pub const REPLY_IN_USE: i32 = -2;
pub const REPLY_NO_SPACE: i32 = -3;

/// Word indices of `PeerAudioWire` (every field is one 32-bit big-endian word; `pcm` is 112 words of two `int16` each).
pub mod word {
    pub const VERSION: usize = 0;
    pub const REQUEST: usize = 1;
    pub const RESPONSE: usize = 2;
    pub const COMMAND: usize = 3;
    pub const BANK: usize = 4;
    pub const GENERATION: usize = 5;
    pub const OFFSET: usize = 6;
    pub const COUNT: usize = 7;
    pub const RESULT: usize = 8;
    pub const EPOCH: usize = 9;
    pub const HEARTBEAT: usize = 10;
    pub const RESERVED: usize = 11;
    pub const PCM: usize = 13;
    pub const PCM_WORDS: usize = 112;
    pub const VOICE_TYPES: usize = 125;
    pub const VOICE_STARTS: usize = 126;
    pub const RENDERER_GENERATION: usize = 127;
}

/// `enum PeerAudioCommand`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Command {
    WriteRenderer = 5,
    ActivateRenderer = 6,
    RetireRenderer = 7,
    VoiceWrite = 10,
    VoiceInstall = 11,
    VoiceRetire = 13,
    VoiceCount = 14,
    PoolReserve = 15,
    PoolWrite = 16,
    PoolPublish = 17,
    PoolClear = 18,
    PoolFree = 19,
    Stats = 20,
}

impl Command {
    pub const ALL: [Command; 13] = [
        Self::WriteRenderer,
        Self::ActivateRenderer,
        Self::RetireRenderer,
        Self::VoiceWrite,
        Self::VoiceInstall,
        Self::VoiceRetire,
        Self::VoiceCount,
        Self::PoolReserve,
        Self::PoolWrite,
        Self::PoolPublish,
        Self::PoolClear,
        Self::PoolFree,
        Self::Stats,
    ];

    pub fn from_number(n: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|c| *c as u32 == n)
    }
}

/// What the device file says about the peer's memory (`[adapter.peer_audio]`): the model never carries a number of its own for these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry {
    /// `digital_tracks`: the tracks a voice type's voices may cover (`PEER_AUDIO_TRACKS`).
    pub tracks: u32,
    /// `voice_types`: slots of the voice arena.
    pub voice_types: u32,
    /// `voice_stride`: bytes of one slot.
    pub voice_stride: u32,
    /// `voice_code_bytes`: the most code a packed voice holds.
    pub voice_code_bytes: u32,
    /// `pool_entries`: sample entries of each voice type.
    pub pool_entries: u32,
    /// `heap_bytes`: the PCM memory the pool places samples in.
    pub heap_bytes: u32,
}

/// A request the model cannot answer as the real receiver does. It stops the run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeerWireError(pub String);

impl fmt::Display for PeerWireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "peer link model: {}", self.0)
    }
}

/// The mailbox words as the peer sees them (the board's window at the device's `peer_mailbox`), by word index.
pub trait WireWindow {
    fn word(&self, index: usize) -> u32;
    fn set_word(&mut self, index: usize, value: u32);

    /// The `i`-th `int16` of `pcm` (big endian: the first halfword is the high half of its word).
    fn pcm(&self, i: usize) -> u16 {
        let w = self.word(word::PCM + i / 2);
        if i.is_multiple_of(2) {
            (w >> 16) as u16
        } else {
            w as u16
        }
    }
}
