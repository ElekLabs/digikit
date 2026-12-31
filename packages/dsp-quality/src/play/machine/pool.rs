//! The sample pool as a case leaves it for the voice.

use std::{fs, path::Path};

use crate::{
    machine::{MachineRig, placement::MachineBuild, publish, spec::MachineSpec},
    plan::{Load, PoolState, Sample},
};

/// The planes of the first sample, and the room that each sample has in them.
const PLANE_L: u32 = 0x200f_0000;
const PLANE_R: u32 = 0x200f_8000;
const ROOM: u32 = 0x4000;
const TOKEN: u32 = 7;
/// Words of a sample's record and of its control set.
const RECORD: u32 = 8;
const CONTROL: u32 = 4;
/// A plane address with nothing behind it.
const NO_PLANE: u32 = 0xffff_fff0;

#[derive(Default)]
pub(super) struct Pool {
    /// The word address of the records and of the control sets.
    records: u32,
    controls: Option<u32>,
    /// The slot and token of each published sample.
    published: Vec<(u32, u32)>,
}

impl Pool {
    pub(super) fn publish(
        rig: &mut MachineRig<'_>,
        built: &MachineBuild,
        spec: &MachineSpec,
        loads: &[Load],
        dir: &Path,
    ) -> Result<Self, String> {
        if loads.is_empty() {
            return Ok(Self::default());
        }
        let data = |symbol: Option<&str>| -> Result<u32, String> {
            let symbol = symbol.ok_or("The module declares no sample-pool symbol.")?;
            built
                .data
                .get(symbol)
                .map(|address| address / 4)
                .ok_or_else(|| format!("the image has no data symbol {symbol}"))
        };
        let mut pool = Self {
            records: data(spec.sample_records.as_deref())?,
            controls: spec
                .sample_control
                .as_deref()
                .map(|symbol| data(Some(symbol)))
                .transpose()?,
            published: Vec::new(),
        };
        let (mut left, mut right) = (PLANE_L, PLANE_R);
        for load in loads {
            pool.put(rig, load.slot, &load.sample, left, right, dir)?;
            if let Some(next) = &load.followed_by {
                let after = 2 * load.sample.frames;
                pool.put(rig, load.slot + 1, next, left + after, right + after, dir)?;
            }
            left += ROOM;
            right += ROOM;
            if let Some(state) = load.state {
                pool.leave(rig, load.slot, state)?;
            }
        }
        Ok(pool)
    }

    fn put(
        &mut self,
        rig: &mut MachineRig<'_>,
        slot: u32,
        sample: &Sample,
        left: u32,
        right: u32,
        dir: &Path,
    ) -> Result<(), String> {
        let path = dir.join(&sample.file);
        let bytes = fs::read(&path).map_err(|err| format!("{}: {err}", path.display()))?;
        let pcm: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&word| u16::from_le_bytes(word))
            .collect();
        let frames = sample.frames as usize;
        let channel = |from: usize| {
            pcm.get(from..from + frames)
                .ok_or_else(|| format!("{} has too few PCM frames", path.display()))
        };
        let first = channel(0)?;
        let second = if sample.channels == 1 {
            first
        } else {
            channel(frames)?
        };
        let token = TOKEN + self.published.len() as u32;
        publish(
            rig,
            self.records,
            slot,
            sample.rate,
            sample.channels,
            token,
            first,
            second,
            left / 4,
            right / 4,
        );
        self.published.push((slot, token));
        Ok(())
    }

    fn leave(&self, rig: &mut MachineRig<'_>, slot: u32, state: PoolState) -> Result<(), String> {
        let record = self.records + RECORD * slot;
        let (word, value) = match state {
            PoolState::NotReady => (record, 0),
            PoolState::Closed => (
                self.controls
                    .ok_or("The module declares no sample control symbol.")?
                    + CONTROL * slot,
                1,
            ),
            PoolState::BadFormat => (record + 5, 2),
            PoolState::Empty => (record + 2, 0),
        };
        rig.poke(word, value);
        // a voice that reads such an entry reads nothing that was published
        rig.poke(record + 6, NO_PLANE);
        rig.poke(record + 7, NO_PLANE);
        Ok(())
    }

    /// The firmware replaced the sample of `slot`: the entry has a new token.
    pub(super) fn replace(&self, rig: &mut MachineRig<'_>, slot: u32) -> Result<(), String> {
        let (_, token) = self
            .published
            .iter()
            .find(|&&(published, _)| published == slot)
            .ok_or_else(|| format!("No sample is loaded in slot {slot}."))?;
        rig.poke(self.records + RECORD * slot + 1, token + 1);
        Ok(())
    }

    /// The byte address and length of the count of readers of the first sample, which a voice leaves at 0.
    pub(super) fn count_word(&self) -> Option<(u32, u32)> {
        let &(slot, _) = self.published.first()?;
        Some((4 * (self.controls? + CONTROL * slot) + 4, 1))
    }
}
