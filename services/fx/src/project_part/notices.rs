//! What the user is to be told about the values fx keeps in the project.
use dkrt_abi::dsp::MAX_FX;

/// The characters of an effect's name a toast shows.
pub(crate) const NAME_MAX: usize = 12;

/// The name a notice shows for an effect of `module`: the last part of the module id.
pub(crate) fn short_name(module: &[u8]) -> [u8; NAME_MAX] {
    let tail = module.rsplit(|c| *c == b'/').next().unwrap_or(module);
    let mut short = [0u8; NAME_MAX];
    let n = tail.len().min(NAME_MAX);
    short[..n].copy_from_slice(&tail[..n]);
    short
}

/// What the user is to be told: the values of an effect were not kept (its name), or the part of the project is not readable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    None,
    NotKept([u8; NAME_MAX]),
    Ignored,
    /// The values changed since the save before are not in this save.
    NotSaved,
}

/// The notices of one verb: at most one for each effect row and each send cell, and the two about the part.
pub struct Notices {
    items: [Notice; 2 * MAX_FX + 2],
    n: usize,
}

impl Notices {
    pub(crate) fn none() -> Notices {
        Notices {
            items: [Notice::None; 2 * MAX_FX + 2],
            n: 0,
        }
    }

    pub(crate) fn push(&mut self, notice: Notice) {
        if self.n < self.items.len() {
            self.items[self.n] = notice;
            self.n += 1;
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = Notice> + '_ {
        self.items[..self.n].iter().copied()
    }
}
