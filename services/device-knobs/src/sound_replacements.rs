//! [`SoundReplacements`]: the tracks of each kit whose sound was replaced as a whole. A mark stays until the reader takes it.
//!
//! The marks belong to the project as it was loaded, which its live stamp names: a load and a New give a new stamp, a save keeps it. The marks of another stamp are
//! none. They live as long as the service's file; a reload of the service carries them ([`SoundReplacements::export`]).

/// The kits that can have a mark: the 128 of a project and its temporary one.
pub const KITS: usize = 129;
/// The bytes of one kit in the exported form: its place and its tracks, big-endian.
const ENTRY: usize = 8;
/// The most bytes of the exported form: the stamp and every kit.
pub const EXPORT_MAX: usize = 4 + KITS * ENTRY;

#[derive(Clone, Copy)]
struct Marks {
    /// Where the kit lies in the project's data.
    kit: u32,
    /// Bit `t`: track `t`. An entry with no bit is free.
    tracks: u32,
}

const FREE: Marks = Marks { kit: 0, tracks: 0 };

pub struct SoundReplacements {
    /// The live stamp of the project that the marks belong to.
    stamp: u32,
    kits: [Marks; KITS],
}

impl SoundReplacements {
    /// No mark. All its bytes are zero.
    pub const NONE: SoundReplacements = SoundReplacements {
        stamp: 0,
        kits: [FREE; KITS],
    };

    /// The entry of `kit` of the project `stamp`, if it has a mark.
    fn entry(&mut self, stamp: u32, kit: u32) -> Option<&mut Marks> {
        if stamp != self.stamp {
            return None;
        }
        self.kits.iter_mut().find(|m| m.tracks != 0 && m.kit == kit)
    }

    /// The sounds of `tracks` of the kit at `kit` are other ones now. `stamp` and `kit` are 0 while there is no project: nothing is marked.
    pub fn mark(&mut self, stamp: u32, kit: u32, tracks: u32) {
        if stamp == 0 || kit == 0 || tracks == 0 {
            return;
        }
        if stamp != self.stamp {
            // field by field: a copy of `NONE` would put the table on the stack
            self.stamp = stamp;
            for m in &mut self.kits {
                m.tracks = 0;
            }
        }
        if let Some(m) = self.entry(stamp, kit) {
            m.tracks |= tracks;
        } else if let Some(free) = self.kits.iter_mut().find(|m| m.tracks == 0) {
            *free = Marks { kit, tracks };
        }
    }

    /// The marked tracks of the kit at `kit`.
    pub fn marked(&self, stamp: u32, kit: u32) -> u32 {
        if stamp != self.stamp {
            return 0;
        }
        self.kits
            .iter()
            .find(|m| m.tracks != 0 && m.kit == kit)
            .map_or(0, |m| m.tracks)
    }

    /// The reader has seen to the marks of `tracks` of the kit at `kit`.
    pub fn take(&mut self, stamp: u32, kit: u32, tracks: u32) {
        if let Some(m) = self.entry(stamp, kit) {
            m.tracks &= !tracks;
        }
    }

    /// Write the marks into `out`; the bytes written.
    pub fn export(&self, out: &mut [u8]) -> usize {
        let Some((stamp, entries)) = out.split_first_chunk_mut::<4>() else {
            return 0;
        };
        *stamp = self.stamp.to_be_bytes();
        let mut len = stamp.len();
        for (marks, bytes) in self
            .kits
            .iter()
            .filter(|m| m.tracks != 0)
            .zip(entries.as_chunks_mut::<ENTRY>().0)
        {
            let (kit, tracks) = bytes.split_at_mut(4);
            kit.copy_from_slice(&marks.kit.to_be_bytes());
            tracks.copy_from_slice(&marks.tracks.to_be_bytes());
            len += ENTRY;
        }
        len
    }

    /// Take the marks of `bytes`, which [`SoundReplacements::export`] wrote.
    pub fn import(&mut self, bytes: &[u8]) {
        let Some((stamp, entries)) = bytes.split_first_chunk::<4>() else {
            return;
        };
        self.stamp = u32::from_be_bytes(*stamp);
        for (marks, entry) in self.kits.iter_mut().zip(entries.as_chunks::<ENTRY>().0) {
            let (kit, tracks) = entry.split_at(4);
            marks.kit = word(kit);
            marks.tracks = word(tracks);
        }
    }
}

fn word(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0, |v, b| v << 8 | u32::from(*b))
}

#[cfg(test)]
mod tests;
