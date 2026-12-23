//! The project scope of the bound project: `get`, `put` and `remove`.
use crate::current_project::*;
use crate::dkp::{self};
use dkrt_sdk::proto::{E_SET_NOKEY, E_SET_OFF};
use dkrt_sdk::OK;

use crate::dkp::{Refused, Room};

impl CurrentProject {
    // ---- the project scope (UI task) -------------------------------------------------------------------------------------------------

    /// `dk_settings_get` on the project scope: no current project is `E_SET_NOKEY`.
    pub fn get(&self, owner: &[u8], key: &[u8], out: &mut [u8]) -> i32 {
        if !self.is_bound() {
            return E_SET_NOKEY;
        }
        dkp::get(&self.live.0, owner, key, out)
    }

    /// `dk_settings_put`: no current project is `E_SET_OFF`; a put of the stored value changes nothing and sets no dirty flag.
    pub fn put(&mut self, owner: &[u8], key: &[u8], value: &[u8]) -> i32 {
        if !self.is_bound() {
            return E_SET_OFF;
        }
        let room = self.room();
        match dkp::put(&mut self.live.0, room, owner, key, value) {
            Ok(true) => {
                self.note_change();
                OK
            }
            Ok(false) => OK,
            Err(status) => status,
        }
    }

    pub fn remove(&mut self, owner: &[u8], key: &[u8]) -> i32 {
        if !self.is_bound() {
            return E_SET_OFF;
        }
        match dkp::remove(&mut self.live.0, owner, key) {
            Ok(true) => {
                self.note_change();
                OK
            }
            Ok(false) => OK,
            Err(status) => status,
        }
    }

    /// The room the module list and the settings may fill: the image less the bytes a record part keeps.
    pub fn room(&self) -> Room {
        Room::keeping(self.reserve as usize)
    }

    /// Keep `bytes` of the image free for a record part (0 gives them back). Safe to repeat; it moves no byte: an image that holds more than the room leaves free stays as it is.
    pub fn keep_room(&mut self, bytes: u32) {
        self.reserve = bytes;
    }

    /// The bytes of the part `tag` in the live image (empty when it has none), `Refused::Off` without a current project.
    pub fn part_bytes(&self, tag: u8) -> Result<&[u8], Refused> {
        if !self.is_bound() {
            return Err(Refused::Off);
        }
        Ok(dkp::part(&self.live.0, tag))
    }

    /// Replace `remove` bytes at `at` of the part `tag` by `insert` bytes of the live image and give them as a window. The image is marked changed (a part that has nothing new does
    /// not call). The part may fill the whole image, also the room kept for it.
    pub fn part_splice(
        &mut self,
        tag: u8,
        at: usize,
        remove: usize,
        insert: usize,
    ) -> Result<&mut [u8], Refused> {
        if !self.is_bound() {
            return Err(Refused::Off);
        }
        let window = dkp::part_splice(&mut self.live.0, tag, at, remove, insert)?;
        if remove != 0 || insert != 0 {
            self.note_change();
        }
        Ok(&mut self.live.0[window])
    }

    pub(super) fn note_change(&mut self) {
        self.dirty = true;
        self.generation = self.generation.wrapping_add(1);
    }
}
