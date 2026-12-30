//! The sample pool of `peer/pool_body.h`: which entry holds which extent of the heap. The PCM itself is not stored.

use super::layout::*;
use super::model::PeerWireModel;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum State {
    #[default]
    Free = 0,
    Loading = 1,
    Published = 2,
    Clearing = 3,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Entry {
    pub state: State,
    pub start: u32,
    pub frames: u32,
    pub written: u32,
    pub rate: u32,
    pub epoch: u32,
}

impl Entry {
    /// `pool_bytes`: the extent in the heap, whole words.
    fn bytes(&self) -> u32 {
        (self.frames.wrapping_mul(2).wrapping_add(3)) & !3
    }
}

#[derive(Clone, Debug)]
pub(super) struct Pool {
    entries_per_type: u32,
    heap_bytes: u32,
    /// Ids (`slot * entries_per_type + index`) of the entries that hold space, sorted by start.
    pub order: Vec<u16>,
    pub entries: Vec<Entry>,
    /// The entry whose publish waits for the end of the frame, and the hidden one whose space is released then (id + 1; 0 none).
    pending: u32,
    releasing: u32,
}

impl Pool {
    pub fn new(geo: Geometry) -> Self {
        Self {
            entries_per_type: geo.pool_entries,
            heap_bytes: geo.heap_bytes,
            order: Vec::new(),
            entries: vec![Entry::default(); (geo.voice_types * geo.pool_entries) as usize],
            pending: 0,
            releasing: 0,
        }
    }

    pub(super) fn id(&self, slot: usize, index: u32) -> usize {
        slot * self.entries_per_type as usize + index as usize
    }

    /// The extent of `id` is free and the entry holds nothing; its epoch stays.
    fn free(&mut self, id: usize) {
        if self.entries[id].state != State::Free {
            self.order.retain(|o| *o as usize != id);
        }
        if self.pending == id as u32 + 1 {
            self.pending = 0;
        }
        if self.releasing == id as u32 + 1 {
            self.releasing = 0;
        }
        let e = &mut self.entries[id];
        e.state = State::Free;
        e.written = 0;
        e.frames = 0;
    }

    /// A type is installed or retired: nothing of it is in the heap any more. The epochs stay.
    pub(super) fn reset_type(&mut self, slot: usize) {
        for index in 0..self.entries_per_type {
            let id = self.id(slot, index);
            self.free(id);
        }
    }

    /// The entry holds nothing from now on: a published one is hidden at once and its extent released by `commit`; a loading one is freed now.
    fn release(&mut self, id: usize) {
        let e = &mut self.entries[id];
        if e.state == State::Free {
            return;
        }
        e.epoch = if e.epoch.wrapping_add(1) != 0 {
            e.epoch + 1
        } else {
            1
        };
        if e.state == State::Published {
            e.state = State::Clearing;
            self.releasing = id as u32 + 1;
        } else {
            self.free(id);
        }
    }

    /// First fit: the lowest start with `bytes` free between the extents of the other entries.
    fn place(&mut self, id: usize, bytes: u32) -> Option<u32> {
        let mut at = 0u32;
        let mut pos = 0;
        while pos < self.order.len() {
            let other = &self.entries[self.order[pos] as usize];
            if other.start.wrapping_sub(at) >= bytes {
                break;
            }
            at = other.start.wrapping_add(other.bytes());
            pos += 1;
        }
        if pos == self.order.len() && self.heap_bytes.wrapping_sub(at) < bytes {
            return None;
        }
        self.order.insert(pos, id as u16);
        Some(at)
    }

    /// The largest run of free heap bytes between the extents.
    fn largest(&self) -> u32 {
        let (mut at, mut best) = (0u32, 0u32);
        for id in &self.order {
            let other = &self.entries[*id as usize];
            best = best.max(other.start.wrapping_sub(at));
            at = other.start.wrapping_add(other.bytes());
        }
        best.max(self.heap_bytes.wrapping_sub(at))
    }

    /// `peer_pool_commit`, after the voices of a frame: the hidden entry's space is released, the published entry becomes visible.
    pub(super) fn commit(&mut self) {
        if self.releasing != 0 {
            let id = self.releasing as usize - 1;
            self.free(id);
            self.releasing = 0;
        }
        if self.pending != 0 {
            let id = self.pending as usize - 1;
            self.pending = 0;
            self.entries[id].state = State::Published;
        }
    }

    pub(super) fn pending(&self) -> u32 {
        self.pending
    }
    pub(super) fn releasing(&self) -> u32 {
        self.releasing
    }
    pub(super) fn restore_marks(&mut self, pending: u32, releasing: u32) {
        self.pending = pending;
        self.releasing = releasing;
    }
}

impl PeerWireModel {
    /// `peer_pool_command`: POOL_RESERVE .. POOL_FREE.
    pub(super) fn pool_command(&mut self, command: Command, w: &mut dyn WireWindow) -> i32 {
        if command == Command::PoolFree {
            w.set_word(word::GENERATION, self.pool.largest() / 2);
            return REPLY_OK;
        }
        let bank = w.word(word::BANK);
        let (slot, index) = ((bank >> 16) as usize, bank & 0xffff);
        if slot == 0 || slot > self.geo.voice_types as usize {
            return REPLY_INVALID;
        }
        let slot = slot - 1;
        let t = &self.types[slot];
        if !t.active || index >= t.pool_entries {
            return REPLY_INVALID;
        }
        let id = self.pool.id(slot, index);
        let (generation, offset, count) = (
            w.word(word::GENERATION),
            w.word(word::OFFSET),
            w.word(word::COUNT),
        );
        match command {
            Command::PoolClear => {
                self.pool.release(id);
                return REPLY_OK;
            }
            Command::PoolReserve => {
                if generation == 0 || count == 0 {
                    return REPLY_INVALID;
                }
                if count > self.geo.heap_bytes / 2 {
                    return REPLY_NO_SPACE;
                }
                // a replacement hides the old sample and reuses its space at once
                self.pool.release(id);
                self.pool.free(id);
                self.pool.entries[id].frames = count;
                let Some(start) = self.pool.place(id, (count * 2 + 3) & !3) else {
                    self.pool.entries[id].frames = 0;
                    return REPLY_NO_SPACE;
                };
                let e = &mut self.pool.entries[id];
                e.start = start;
                e.rate = generation;
                e.written = 0;
                e.state = State::Loading;
                e.epoch = if e.epoch.wrapping_add(1) != 0 {
                    e.epoch + 1
                } else {
                    1
                };
                w.set_word(word::GENERATION, e.epoch);
                return REPLY_OK;
            }
            _ => {}
        }
        let e = &mut self.pool.entries[id];
        if e.state != State::Loading || generation != e.epoch {
            return REPLY_INVALID;
        }
        match command {
            Command::PoolWrite => {
                if count == 0
                    || count > CHUNK_FRAMES
                    || offset != e.written
                    || count > e.frames.wrapping_sub(offset)
                {
                    return REPLY_INVALID;
                }
                e.written = offset + count;
                REPLY_OK
            }
            Command::PoolPublish => {
                if e.written != e.frames {
                    return REPLY_INVALID;
                }
                self.pool.pending = id as u32 + 1;
                REPLY_OK
            }
            _ => REPLY_INVALID,
        }
    }
}
