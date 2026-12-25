//! The marks of an action row: what the user must know about its keys. A pure decision over the row the source gave and whether its keys are a stock combination.

use super::ActionRow;

/// One thing worth saying about an action's keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Another module holds these keys, or the shortcuts have no room for them: the action does not fire.
    Clash,
    /// The keys are a combination the firmware uses.
    Stock,
    /// The user changed the keys.
    Changed,
    /// The action works on one page only.
    PageOnly,
}

impl Mark {
    /// The marks in the order the user must see them first: the one a row shows, and the one the bottom line explains, is the first that is set.
    pub const ORDER: [Mark; 4] = [Mark::Clash, Mark::Stock, Mark::PageOnly, Mark::Changed];

    /// The one character a row shows before its keys (the small font has no bullet: `+` stands for a change).
    pub const fn symbol(self) -> char {
        match self {
            Mark::Clash => '!',
            Mark::Stock => '*',
            Mark::PageOnly => 'P',
            Mark::Changed => '+',
        }
    }

    const fn bit(self) -> u8 {
        match self {
            Mark::Clash => 1,
            Mark::Stock => 2,
            Mark::Changed => 4,
            Mark::PageOnly => 8,
        }
    }
}

/// The set of marks of one row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    bits: u8,
}

impl Marks {
    /// The marks of `row`; `stock` says its keys are a stock combination.
    pub fn of(row: &ActionRow, stock: bool) -> Marks {
        let mut bits = 0;
        for (mark, on) in [
            (Mark::Clash, row.clashed_by.is_some() || row.dropped),
            (Mark::Stock, stock),
            (Mark::Changed, row.changed),
            (Mark::PageOnly, row.page_only),
        ] {
            if on {
                bits |= mark.bit();
            }
        }
        Marks { bits }
    }

    pub fn has(&self, mark: Mark) -> bool {
        self.bits & mark.bit() != 0
    }

    /// The mark a row shows, or `None` for a row with none.
    pub fn first(&self) -> Option<Mark> {
        Mark::ORDER.into_iter().find(|m| self.has(*m))
    }

    /// The marks in their order.
    pub fn iter(&self) -> impl Iterator<Item = Mark> + '_ {
        Mark::ORDER.into_iter().filter(|m| self.has(*m))
    }
}

#[cfg(test)]
mod tests;
