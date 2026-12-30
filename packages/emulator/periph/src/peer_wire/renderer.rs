//! The renderer slot commands of the receiver (`peer/renderer.h`): only the bookkeeping that decides their answers. No slot memory is kept (no frame calls a staged renderer).

use super::layout::*;
use crate::snap::{Reader, Result, Writer};

/// `PEER_AUDIO_RENDERER_WORDS`: `PA_RENDERER_SLOT_BYTES / 2` of the generated layout.
pub const RENDERER_WORDS: u32 = 512;
/// `DK_PCM_RENDER_ABI` (sdk/include/dk/sample/pcm_render.h, written by hand there and here): the `offset` of ACTIVATE_RENDERER.
pub const RENDER_ABI: u32 = 1;

/// `PeerRenderer`.
#[derive(Clone, Debug, Default)]
pub(super) struct Renderer {
    /// One-based slot, zero uses the resident renderer.
    active: u32,
    last_generation: u32,
    staged_generation: u32,
    staged_words: u32,
}

impl Renderer {
    /// `renderer_spare`: the slot a write or an activation targets.
    fn spare(&self) -> u32 {
        u32::from(self.active == 1)
    }

    /// WRITE_RENDERER (`renderer_write`).
    pub(super) fn write(&mut self, generation: u32, offset: u32, count: u32) -> i32 {
        if generation <= self.last_generation
            || offset > RENDERER_WORDS
            || count == 0
            || count > CHUNK_FRAMES
            || count > RENDERER_WORDS - offset
        {
            return REPLY_INVALID;
        }
        if offset != 0 && (offset != self.staged_words || generation != self.staged_generation) {
            return REPLY_INVALID;
        }
        self.staged_words = offset + count;
        self.staged_generation = generation;
        REPLY_OK
    }

    /// ACTIVATE_RENDERER (`renderer_activate`): `offset` carries the ABI version.
    pub(super) fn activate(&mut self, generation: u32, offset: u32, count: u32) -> i32 {
        if offset != RENDER_ABI
            || generation == 0
            || generation != self.staged_generation
            || count != self.staged_words
        {
            return REPLY_INVALID;
        }
        self.active = self.spare() + 1;
        self.last_generation = generation;
        self.staged_generation = 0;
        self.staged_words = 0;
        REPLY_OK
    }

    /// RETIRE_RENDERER.
    pub(super) fn retire(&mut self, generation: u32) -> i32 {
        if self.active == 0 || generation != self.last_generation {
            return REPLY_INVALID;
        }
        self.active = 0;
        self.staged_generation = 0;
        self.staged_words = 0;
        REPLY_OK
    }

    /// The word the receiver writes to `renderer_generation` after every command.
    pub(super) fn generation_word(&self) -> u32 {
        if self.active != 0 {
            self.last_generation
        } else {
            0
        }
    }

    pub(super) fn snap_save(&self, w: &mut Writer) {
        for v in [
            self.active,
            self.last_generation,
            self.staged_generation,
            self.staged_words,
        ] {
            w.u32(v);
        }
    }

    pub(super) fn snap_load(&mut self, r: &mut Reader) -> Result<()> {
        for v in [
            &mut self.active,
            &mut self.last_generation,
            &mut self.staged_generation,
            &mut self.staged_words,
        ] {
            *v = r.u32()?;
        }
        Ok(())
    }
}
