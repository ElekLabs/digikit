//! [`SoundReplacements`]: how often the sound of a track of a kit was replaced as a whole. A reader compares the number with the one it saw before.
//!
//! The counts live as long as the service's file; a reload of the service carries them ([`SoundReplacements::export`]). A new start begins at 0, which happens only
//! when the modules that use the service start new too.

/// The tracks of a kit that have a count. A device with fewer tracks leaves the rest at 0.
pub const TRACKS: usize = 16;
/// The kits that can have a count: the 128 of a project and its temporary one.
pub const KITS: usize = 129;
/// The bytes of one kit in the exported form: its place and a count for each track, big-endian.
const ENTRY: usize = 4 + 2 * TRACKS;
/// The most bytes of the exported form.
pub const EXPORT_MAX: usize = KITS * ENTRY;

#[derive(Clone, Copy)]
struct Counts {
    /// Where the kit lies in the project's data. No kit lies at 0, so 0 is a free entry.
    kit: u32,
    tracks: [u16; TRACKS],
}

const FREE: Counts = Counts {
    kit: 0,
    tracks: [0; TRACKS],
};

pub struct SoundReplacements {
    kits: [Counts; KITS],
}

impl SoundReplacements {
    /// No replacement yet. All its bytes are zero.
    pub const NONE: SoundReplacements = SoundReplacements { kits: [FREE; KITS] };

    /// The entry of `kit`, a free one taken for it.
    fn entry(&mut self, kit: u32) -> Option<&mut Counts> {
        let at = self.kits.iter().position(|c| c.kit == kit || c.kit == 0)?;
        let found = self.kits.get_mut(at)?;
        found.kit = kit;
        Some(found)
    }

    /// The sound of `track` of the kit at `kit` is another one now.
    pub fn replaced(&mut self, kit: u32, track: u32) {
        if kit == 0 {
            return;
        }
        if let Some(count) = self
            .entry(kit)
            .and_then(|c| c.tracks.get_mut(track as usize))
        {
            *count = count.wrapping_add(1);
        }
    }

    /// Every sound of the kit at `kit` is another one now.
    pub fn kit_replaced(&mut self, kit: u32) {
        for track in 0..TRACKS as u32 {
            self.replaced(kit, track);
        }
    }

    /// The count of `track` of the kit at `kit`.
    pub fn count(&self, kit: u32, track: u32) -> u32 {
        self.kits
            .iter()
            .find(|c| c.kit == kit)
            .and_then(|c| c.tracks.get(track as usize))
            .map_or(0, |n| u32::from(*n))
    }

    /// Write the counts into `out`; the bytes written.
    pub fn export(&self, out: &mut [u8]) -> usize {
        let mut len = 0;
        for (counts, bytes) in self
            .kits
            .iter()
            .filter(|c| c.kit != 0)
            .zip(out.chunks_exact_mut(ENTRY))
        {
            let (place, tracks) = bytes.split_at_mut(4);
            place.copy_from_slice(&counts.kit.to_be_bytes());
            for (n, two) in counts.tracks.iter().zip(tracks.chunks_exact_mut(2)) {
                two.copy_from_slice(&n.to_be_bytes());
            }
            len += ENTRY;
        }
        len
    }

    /// Take the counts of `bytes`, which [`SoundReplacements::export`] wrote.
    pub fn import(&mut self, bytes: &[u8]) {
        for (counts, entry) in self.kits.iter_mut().zip(bytes.chunks_exact(ENTRY)) {
            let (place, tracks) = entry.split_at(4);
            counts.kit = place.iter().fold(0, |v, b| v << 8 | u32::from(*b));
            for (n, two) in counts.tracks.iter_mut().zip(tracks.chunks_exact(2)) {
                *n = two.iter().fold(0, |v, b| v << 8 | u16::from(*b));
            }
        }
    }
}

#[cfg(test)]
mod tests;
