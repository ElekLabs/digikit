//! `LastStockAct`: what the stock firmware did last to the kits, loaded them or built them. It decides what an installed project image means for the send amounts.

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Act {
    /// Nothing since the start of fx (power-on): the project counts as existing.
    None = 0,
    /// The stock loader ran on kits of the project.
    Loaded = 1,
    /// The stock initialiser built kits (a new project, a clear).
    Built = 2,
}

/// All-zero bytes are its start state. It is not reset at an install: a later one with no stock act between means the same.
pub(crate) struct LastStockAct {
    act: Act,
    /// The initialiser count last seen.
    ninit: u32,
}

impl LastStockAct {
    pub(crate) const fn new() -> Self {
        LastStockAct {
            act: Act::None,
            ninit: 0,
        }
    }

    /// One pass saw this: whether the loader ran on kits of the project, and the initialiser's count. Both at once count as loaded: an existing project must never go silent or
    /// keep another project's amounts.
    pub(crate) fn note(&mut self, loaded: bool, ninit: u32) {
        if loaded {
            self.act = Act::Loaded;
        } else if ninit != self.ninit {
            self.act = Act::Built;
        }
        self.ninit = ninit;
    }

    /// The kits in RAM are as the initialiser built them: nothing of an installed image goes into them.
    pub(crate) fn built(&self) -> bool {
        self.act == Act::Built
    }
}

#[cfg(test)]
mod tests;
