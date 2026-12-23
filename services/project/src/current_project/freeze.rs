//! Freezing the image for a write and marking it written.
use crate::current_project::*;
use crate::dkp::{self, Image};
use crate::env::Env;
use crate::store_name;

impl CurrentProject {
    /// Freeze the image for a write: its header gets the slot, name and stamp as the firmware lists them now and the write counter `counter`, then its bytes are copied to
    /// `buffer`. Returns their number. A put after this leaves the image dirty (`mark_written`).
    pub fn freeze_into<E: Env + ?Sized>(
        &mut self,
        env: &E,
        buffer: &mut Image,
        write: &WriteLive,
    ) -> u32 {
        let mut head = dkp::head_of(&self.live.0);
        head.device = env.device();
        head.slot = write.slot;
        head.name = write.record.name;
        head.name_len = store_name::trimmed_len_raw(&write.record.name) as u8;
        head.stamp = write.record.stamp;
        dkp::set_head(&mut self.live.0, &head);
        dkp::seal(&mut self.live.0, write.counter);
        let used = dkp::head_of(&self.live.0).used as usize;
        buffer.0[..used].copy_from_slice(&self.live.0[..used]);
        self.frozen_generation = self.generation;
        used as u32
    }

    /// The bytes that `freeze_into` froze were written as `write.to`: the image belongs to that file now, and is clean unless a put came after the freeze.
    pub fn mark_written(&mut self, write: &WriteLive) {
        let mut head = dkp::head_of(&self.live.0);
        head.slot = write.slot;
        head.stamp = write.record.stamp;
        head.name = write.record.name;
        head.counter = write.counter;
        self.file = Some(SourceFile {
            head,
            path: write.to,
        });
        if self.generation == self.frozen_generation {
            self.dirty = false;
        }
        // the file carries the live stamp now: the copy of the loaded file is no longer wanted, and the write's job removed the one that was made
        self.bridge = BridgeState::Idle;
    }
}
