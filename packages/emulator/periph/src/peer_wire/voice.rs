//! The voice commands of `peer/host_body.h`: which types are installed, with what machine type and pool geometry. No code is kept.

// The magic, the ABIs and their header sizes come from `dkheader`, the Rust owner of the packed voice. The word indices of `peer/payload.h` and
// the machine constants of `sdk/include/dk/machines/gen/machine_consts.h` and `gen/sample.h` are written by hand (`header_tests` compares
// the former); an ABI only appends words.
use dkheader::peer_voice::{ABI, HEADER_BYTES, HEADER_BYTES_ABI_3, MAGIC, header_bytes};

use super::layout::*;
use super::model::PeerWireModel;

/// The longest header, the only part of a staged payload an install reads.
pub(super) const HEADER_HALVES: usize = HEADER_BYTES / 2;
pub(super) const W_ABI: usize = 1;
pub(super) const W_NOTE_ON: usize = 4;
pub(super) const W_RENDER: usize = 5;
pub(super) const W_CONTRACT: usize = 6;
pub(super) const W_N_PARAMS: usize = 7;
pub(super) const W_VOICES: usize = 8;
pub(super) const W_STATE_BYTES: usize = 9;
pub(super) const W_STATE_CLEAR_BYTES: usize = 10;
pub(super) const W_CODE_BYTES: usize = 11;
pub(super) const W_POOL_OFFSET: usize = 12;
pub(super) const W_POOL_ENTRIES: usize = 13;
pub(super) const W_DEFAULT: usize = 14;
pub(super) const NO_DEFAULT: u32 = 0xffff_ffff;
/// The word ABI 4 adds after the header of ABI 3.
pub(super) const W_PLAYHEAD_OFFSET: usize = HEADER_BYTES_ABI_3 / 4;
pub(super) const NO_PLAYHEAD: u32 = 0xffff_ffff;
pub(super) const DEFAULTS: usize = 8;
/// `DK_MACHINE_V1`, `DK_MACHINE_STEREO`, `DK_MACHINE_GATE` (sdk/include/dk/machines/gen/machine_consts.h) and `sizeof(dk_sample_pool_entry)`.
pub(super) const MACHINE_V1: u32 = 1;
pub(super) const MACHINE_STEREO: u32 = 256;
pub(super) const MACHINE_GATE: u32 = 512;
pub(super) const MAX_PARAMS: u32 = 8;
pub(super) const POOL_ENTRY_BYTES: u32 = 32;

#[derive(Clone, Debug)]
pub(super) struct VoiceType {
    pub active: bool,
    pub silent: bool,
    /// The machine type the frame's type byte selects.
    pub kit: u32,
    pub staged_generation: u32,
    pub staged_words: u32,
    /// The first halfwords of the staged payload (its header), as MAIN sent them.
    pub header: [u16; HEADER_HALVES],
    pub pool_offset: u32,
    pub pool_entries: u32,
    /// The pool geometry a retire kept for its owner's next install.
    pub keep_offset: u32,
    pub keep_entries: u32,
}

impl Default for VoiceType {
    fn default() -> Self {
        Self {
            active: false,
            silent: false,
            kit: 0,
            staged_generation: 0,
            staged_words: 0,
            header: [0; HEADER_HALVES],
            pool_offset: 0,
            pool_entries: 0,
            keep_offset: 0,
            keep_entries: 0,
        }
    }
}

impl VoiceType {
    fn header_word(&self, index: usize) -> u32 {
        (u32::from(self.header[2 * index]) << 16) | u32::from(self.header[2 * index + 1])
    }

    fn unstage(&mut self) {
        self.staged_generation = 0;
        self.staged_words = 0;
    }
}

impl PeerWireModel {
    /// `peer_voice_command`: VOICE_WRITE, VOICE_INSTALL, VOICE_RETIRE and VOICE_COUNT. The number 12 (the removed VOICE_BIND) is not a
    /// `Command`, so it never gets here.
    pub(super) fn voice_command(&mut self, command: Command, w: &mut dyn WireWindow) -> i32 {
        let (bank, count) = (w.word(word::BANK), w.word(word::COUNT));
        if command == Command::VoiceCount {
            // the counters run or stop (and clear): their block is read by STATS, which the model answers as zeros
            return if count > 1 { REPLY_INVALID } else { REPLY_OK };
        }
        if bank == 0 || bank > self.geo.voice_types {
            return REPLY_INVALID;
        }
        let slot = bank as usize - 1;
        if command == Command::VoiceRetire {
            return self.retire(w, slot);
        }
        if self.types[slot].active {
            return REPLY_IN_USE;
        }
        if command == Command::VoiceInstall {
            let offset = w.word(word::OFFSET);
            let kit = (offset >> 8) & 0xff;
            if offset & !0xff01 != 0
                || kit == 0
                || self.types.iter().any(|t| t.active && t.kit == kit)
            {
                return REPLY_INVALID;
            }
            return self.install(w, slot);
        }
        self.stage(w, slot)
    }

    fn stage(&mut self, w: &mut dyn WireWindow, slot: usize) -> i32 {
        let (generation, offset, count) = (
            w.word(word::GENERATION),
            w.word(word::OFFSET),
            w.word(word::COUNT),
        );
        let total = (HEADER_BYTES as u32 + self.geo.voice_code_bytes) / 2;
        let t = &mut self.types[slot];
        if generation == 0
            || count == 0
            || count > CHUNK_FRAMES
            || offset > total
            || count > total - offset
        {
            return REPLY_INVALID;
        }
        if offset != 0 && (offset != t.staged_words || generation != t.staged_generation) {
            return REPLY_INVALID;
        }
        for i in 0..count as usize {
            if let Some(half) = t.header.get_mut(offset as usize + i) {
                *half = w.pcm(i);
            }
        }
        t.staged_words = offset + count;
        t.staged_generation = generation;
        REPLY_OK
    }

    fn retire(&mut self, w: &mut dyn WireWindow, slot: usize) -> i32 {
        let keep = w.word(word::OFFSET) == 1;
        let t = &mut self.types[slot];
        if keep {
            if t.pool_entries != 0 {
                t.keep_offset = t.pool_offset;
                t.keep_entries = t.pool_entries;
            }
        } else {
            t.keep_offset = 0;
            t.keep_entries = 0;
            self.pool.reset_type(slot);
        }
        let t = &mut self.types[slot];
        t.pool_offset = 0;
        t.pool_entries = 0;
        t.active = false;
        t.silent = false;
        t.unstage();
        w.set_word(word::VOICE_TYPES, w.word(word::VOICE_TYPES) & !(1 << slot));
        REPLY_OK
    }

    fn install(&mut self, w: &mut dyn WireWindow, slot: usize) -> i32 {
        let offset = w.word(word::OFFSET);
        let (adopt, kit) = (offset & 1 != 0, (offset >> 8) & 0xff);
        let count = w.word(word::COUNT);
        if count == 0 {
            // the silent type: no code; the type stays reserved until it is retired
            if !adopt {
                self.pool.reset_type(slot);
                self.types[slot].keep_offset = 0;
                self.types[slot].keep_entries = 0;
            }
            let t = &mut self.types[slot];
            t.silent = true;
            t.pool_offset = 0;
            t.pool_entries = 0;
            t.unstage();
            return self.activate(w, slot, kit);
        }
        let t = &self.types[slot];
        if w.word(word::GENERATION) == 0
            || w.word(word::GENERATION) != t.staged_generation
            || count != t.staged_words
            || count < HEADER_BYTES_ABI_3 as u32 / 2
        {
            return REPLY_INVALID;
        }
        let h = |i| t.header_word(i);
        let Some(header_bytes) = header_bytes(h(W_ABI))
            .map(|bytes| bytes as u32)
            .filter(|bytes| count >= bytes / 2)
        else {
            return REPLY_INVALID;
        };
        let playhead = if h(W_ABI) == ABI {
            h(W_PLAYHEAD_OFFSET)
        } else {
            NO_PLAYHEAD
        };
        let (code_bytes, contract, note_on, render) =
            (h(W_CODE_BYTES), h(W_CONTRACT), h(W_NOTE_ON), h(W_RENDER));
        let (voices, state_bytes, clear_bytes, n_params) = (
            h(W_VOICES),
            h(W_STATE_BYTES),
            h(W_STATE_CLEAR_BYTES),
            h(W_N_PARAMS),
        );
        let (pool_offset, pool_entries) = (h(W_POOL_OFFSET), h(W_POOL_ENTRIES));
        if h(0) != MAGIC
            || code_bytes < 2
            || code_bytes > self.geo.voice_code_bytes
            || code_bytes & 1 != 0
            || count * 2 != header_bytes + code_bytes
            || note_on >= code_bytes
            || render >= code_bytes
            || (note_on | render) & 1 != 0
        {
            return REPLY_INVALID;
        }
        // the state of a voice follows the packed voice in its slot
        let capacity = self
            .geo
            .voice_stride
            .saturating_sub((HEADER_BYTES as u32 + self.geo.voice_code_bytes + 15) & !15);
        if contract & 0xff != MACHINE_V1
            || contract & MACHINE_STEREO != 0
            || contract & !(0xff | MACHINE_GATE) != 0
            || n_params > MAX_PARAMS
            || voices < 1
            || voices > self.geo.tracks
            || state_bytes & 3 != 0
            || state_bytes > capacity
            || voices * state_bytes > capacity
            || clear_bytes > state_bytes
        {
            return REPLY_INVALID;
        }
        if pool_entries > self.geo.pool_entries
            || pool_offset & 3 != 0
            || (pool_entries == 0 && pool_offset != 0)
            || (pool_entries != 0
                && (pool_offset < clear_bytes
                    || pool_offset > state_bytes
                    || pool_entries * POOL_ENTRY_BYTES > state_bytes - pool_offset))
        {
            return REPLY_INVALID;
        }
        // `peer_voice_playhead_fits`: none, or a whole word in the part of the state that note_on clears
        if playhead != NO_PLAYHEAD
            && (playhead & 3 != 0 || playhead >= clear_bytes || clear_bytes - playhead < 4)
        {
            return REPLY_INVALID;
        }
        for i in 0..DEFAULTS {
            let d = h(W_DEFAULT + i);
            if d != NO_DEFAULT && (d > 0xffff || i as u32 >= n_params) {
                return REPLY_INVALID;
            }
        }
        if (0..VOICE_RANGES).any(|i| w.pcm(i) > w.pcm(VOICE_RANGES + i)) {
            return REPLY_INVALID;
        }
        let keeps = adopt
            && pool_entries != 0
            && t.keep_entries == pool_entries
            && t.keep_offset == pool_offset;
        // only now: a refused install leaves the pool as it was
        if !keeps {
            self.pool.reset_type(slot);
        }
        let t = &mut self.types[slot];
        t.silent = false;
        t.pool_offset = pool_offset;
        t.pool_entries = pool_entries;
        t.keep_offset = 0;
        t.keep_entries = 0;
        t.unstage();
        self.activate(w, slot, kit)
    }

    fn activate(&mut self, w: &mut dyn WireWindow, slot: usize, kit: u32) -> i32 {
        let t = &mut self.types[slot];
        t.kit = kit;
        t.active = true;
        w.set_word(word::VOICE_TYPES, w.word(word::VOICE_TYPES) | (1 << slot));
        REPLY_OK
    }
}
