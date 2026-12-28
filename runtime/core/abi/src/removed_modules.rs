//! `RemovedModules`: the modules the user removed (an unload, or an untick in DIGIKIT > MODULES) while one project was open. The system package holds it in the RAM that a soft
//! reset keeps, so that a restart does not bring a removed module back; nothing of it is on the card, and a power-off forgets it. A project service asks it
//! (`CoreApi::module_removed`). Pure: the memory and the flush of its cache are the caller's.
//!
//! A module is named by the leaf of its file's path (`<author>-<name>.dkm`), the one part that both a path of the selection and a project's module id give.
//!
//! The set counts for one project, named by a number the project service chooses (`open_for`, 0: no project). Another number empties the set, so what was removed while one
//! project was open is never taken from another. A removal while the set counts for no project is dropped: no project was known that it could be of.
//!
//! Every verb that changes the set says so, so that the caller writes the cache back only then.
use dkrt_sdk::REC_CEIL;

const MAGIC: u32 = 0x524d_564d; // "RMVM"

/// All bit patterns are values: what the RAM held at power-on is told apart by the magic and the check word, and counts as an empty set.
#[repr(C)]
pub struct RemovedModules {
    magic: u32,
    check: u32,
    project: u32,
    count: u32,
    ids: [u32; REC_CEIL],
}

/// FNV-1a (32 bits) of the file name of `path` (after its last `/`, up to a NUL).
fn leaf(path: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for &byte in path {
        if byte == 0 {
            break;
        }
        if byte == b'/' {
            hash = 0x811c_9dc5;
        } else {
            hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
    }
    hash
}

impl RemovedModules {
    pub const fn new() -> RemovedModules {
        RemovedModules {
            magic: 0,
            check: 0,
            project: 0,
            count: 0,
            ids: [0; REC_CEIL],
        }
    }

    fn sum(&self) -> u32 {
        let mut sum = MAGIC ^ self.project.rotate_left(16) ^ self.count;
        for &id in self.ids.iter().take(self.count as usize) {
            sum = sum.rotate_left(5) ^ id;
        }
        sum
    }

    /// Is the memory a set? What it held at power-on is not.
    fn valid(&self) -> bool {
        self.magic == MAGIC && self.count as usize <= REC_CEIL && self.check == self.sum()
    }

    /// Make the memory a set: an empty one when it holds none.
    fn open(&mut self) {
        if !self.valid() {
            self.magic = MAGIC;
            self.project = 0;
            self.count = 0;
            self.seal();
        }
    }

    fn seal(&mut self) {
        self.check = self.sum();
    }

    fn position(&self, id: u32) -> Option<usize> {
        self.ids[..self.count as usize]
            .iter()
            .position(|&held| held == id)
    }

    /// The set counts for `project` from now on; another one than it counted for empties it. True when the set changed.
    pub fn open_for(&mut self, project: u32) -> bool {
        if self.valid() && self.project == project {
            return false;
        }
        self.open();
        self.project = project;
        self.count = 0;
        self.seal();
        true
    }

    /// Was the module at `path` removed, and not taken back, since the set counts for its project?
    pub fn holds(&self, path: &[u8]) -> bool {
        self.valid() && self.position(leaf(path)).is_some()
    }

    /// The user removed the module at `path`. A full set drops its oldest entry. True when the set changed.
    pub fn remove(&mut self, path: &[u8]) -> bool {
        let id = leaf(path);
        if !self.valid() || self.project == 0 || self.position(id).is_some() {
            return false;
        }
        if self.count as usize == REC_CEIL {
            self.ids.copy_within(1.., 0);
            self.count -= 1;
        }
        self.ids[self.count as usize] = id;
        self.count += 1;
        self.seal();
        true
    }

    /// The user added the module at `path` again. True when the set changed.
    pub fn add(&mut self, path: &[u8]) -> bool {
        if !self.valid() {
            return false;
        }
        let Some(at) = self.position(leaf(path)) else {
            return false;
        };
        self.ids.copy_within(at + 1..self.count as usize, at);
        self.count -= 1;
        self.seal();
        true
    }
}

impl Default for RemovedModules {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
